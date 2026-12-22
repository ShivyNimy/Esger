"""What each provider is sent, and how its replies and errors are read. The formats follow the public docs."""

import base64

import pytest

from esger.brains import BrainError, Message, Part, make_brain
from esger.brains.check import check
from esger.brains.openai import transcribe
from tests.model_server import ModelServer

TALK = [
    Message("user", [Part("text", "The user says: hi")]),
    Message("assistant", [Part("text", "look")]),
    Message("user", [Part("text", "Now what?"), Part("image", data=b"\xff\xd8jpeg")]),
]
PICTURE = base64.b64encode(b"\xff\xd8jpeg").decode()


async def ask(brain, messages=TALK):
    try:
        return "".join([text async for text in brain.stream("SYSTEM", messages)])
    finally:
        await brain.close()


def gemini(*texts, **extra):
    return [{"candidates": [{"content": {"parts": [{"text": t}]}, **extra}]} for t in texts]


async def test_gemini():
    thinking = [{"candidates": [{"content": {"parts": [{"text": "hmm", "thought": True}]}}]}]
    with ModelServer(thinking + gemini("click ", "3\n", finishReason="STOP")) as server:
        assert await ask(make_brain("gemini", "secret", url=server.url)) == "click 3\n"
        path, headers, body = server.requests[0]
    assert path == "/models/gemini-helium:streamGenerateContent?alt=sse"
    assert {k.lower(): v for k, v in headers.items()}["x-goog-api-key"] == "secret"
    assert body["systemInstruction"] == {"parts": [{"text": "SYSTEM"}]}
    assert [c["role"] for c in body["contents"]] == ["user", "model", "user"]
    assert body["contents"][2]["parts"][1] == {"inlineData": {"mimeType": "image/jpeg", "data": PICTURE}}
    assert body["generationConfig"]["thinkingConfig"] == {"thinkingLevel": "LOW"}


def quota(kind, delay="7s"):
    details = [
        {"@type": "type.googleapis.com/google.rpc.QuotaFailure", "violations": [{"quotaId": f"GenerateRequests{kind}PerProjectPerModel-FreeTier"}]},
        {"@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": delay},
    ]  # fmt: skip
    return 429, {"error": {"code": 429, "message": "You exceeded your current quota", "details": details}}, {}


async def test_gemini_moves_to_the_next_model_when_a_quota_runs_out():
    with ModelServer(quota("PerDay"), gemini("done A"), gemini("done B")) as server:
        brain = make_brain("gemini", "k", url=server.url)
        assert "".join([t async for t in brain.stream("S", TALK)]) == "done A"
        assert "".join([t async for t in brain.stream("S", TALK)]) == "done B"  # doesn't retry the used-up one
        await brain.close()
        used = [path.split("/")[2].split(":")[0] for path, _, _ in server.requests]
    assert used == ["gemini-helium", "gemini-3.8-flash", "gemini-3.8-flash"]


async def test_gemini_says_how_long_to_wait_when_every_model_is_busy():
    with ModelServer(*[quota("PerMinute", "12.5s")] * 4) as server:
        with pytest.raises(BrainError) as error:
            await ask(make_brain("gemini", "k", url=server.url))
    assert error.value.kind == "limit" and 10 < error.value.retry_after < 14


async def test_gemini_explains_a_wrong_key():
    bad = 400, {"error": {"code": 400, "message": "API key not valid. Please pass a valid API key."}}, {}
    with ModelServer(bad) as server:
        with pytest.raises(BrainError, match="was not accepted") as error:
            await ask(make_brain("gemini", "k", url=server.url))
        assert len(server.requests) == 1 and error.value.kind == "key"


async def test_openai():
    events = [
        {"type": "response.created"},
        {"type": "response.output_text.delta", "delta": 'open "note'},
        {"type": "response.output_text.delta", "delta": 'pad"\n'},
        {"type": "response.completed"},
    ]
    with ModelServer(events) as server:
        assert await ask(make_brain("openai", "secret", url=server.url)) == 'open "notepad"\n'
        path, headers, body = server.requests[0]
    assert path == "/responses" and headers["Authorization"] == "Bearer secret"
    assert body["model"] == "gpt-6.1-terra" and body["instructions"] == "SYSTEM" and body["store"] is False
    assert body["input"][1] == {"role": "assistant", "content": [{"type": "output_text", "text": "look"}]}
    assert body["input"][2]["content"][1]["image_url"] == f"data:image/jpeg;base64,{PICTURE}"
    assert body["reasoning"] == {"effort": "low"} and "service_tier" not in body


async def test_openai_fastest_and_failure():
    failed = [{"type": "response.failed", "response": {"error": {"message": "server overloaded"}}}]
    with ModelServer(failed) as server:
        with pytest.raises(BrainError, match="overloaded"):
            await ask(make_brain("openai", "k", speed="fastest", url=server.url))
        body = server.requests[0][2]
    assert body["reasoning"] == {"effort": "none"} and body["service_tier"] == "fast"


async def test_openai_speech_to_text():
    with ModelServer((200, {"text": " open my notes "}, {"Content-Type": "application/json"})) as server:
        brain = make_brain("openai", "k", url=server.url)
        assert await transcribe(brain.http, "k", b"RIFFdata", server.url) == "open my notes"
        await brain.close()
        path, _, body = server.requests[0]
    assert path == "/audio/transcriptions" and b"RIFFdata" in body["raw"] and b"gpt-transcribe" in body["raw"]


async def test_anthropic():
    events = [
        {"type": "message_start"},
        {"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": "hmm"}},
        {"type": "content_block_delta", "delta": {"type": "text_delta", "text": "press ctrl+s\n"}},
        {"type": "message_delta", "delta": {"stop_reason": "end_turn"}},
    ]
    with ModelServer(events) as server:
        assert await ask(make_brain("anthropic", "secret", url=server.url)) == "press ctrl+s\n"
        path, headers, body = server.requests[0]
    headers = {k.lower(): v for k, v in headers.items()}
    assert path == "/messages" and headers["x-api-key"] == "secret" and headers["anthropic-version"]
    assert body["system"][0]["text"] == "SYSTEM" and body["output_config"] == {"effort": "high"}
    assert body["model"] == "claude-fable-5-2" and body["max_tokens"] == 32768
    assert body["messages"][2]["content"][1]["source"]["data"] == PICTURE and "temperature" not in body


async def test_fable_uses_adaptive_thinking_even_in_fastest_mode():
    with ModelServer([{"type": "content_block_delta", "delta": {"type": "text_delta", "text": "done"}}]) as server:
        brain = make_brain("anthropic", "secret", speed="fastest", url=server.url)
        assert await ask(brain) == "done"
        body = server.requests[0][2]
    assert body["output_config"] == {"effort": "low"}
    assert "thinking" not in body  # Fable rejects thinking=disabled.


async def test_local_server():
    with ModelServer("<think>let me see</think>click 3\n") as server:
        brain = make_brain("local", "", "qwen", url=server.url + "/v1")
        assert await ask(brain) == "click 3\n"
        path, headers, body = server.requests[0]
    assert path == "/v1/chat/completions" and "Authorization" not in headers
    assert body["messages"][0] == {"role": "system", "content": "SYSTEM"}
    assert body["messages"][2] == {"role": "assistant", "content": "look"}
    assert body["messages"][3]["content"][1]["image_url"]["url"].endswith(PICTURE)


async def test_local_model_that_cannot_see_gets_no_picture():
    with ModelServer("look") as server:
        await ask(make_brain("local", "", "tiny", url=server.url, sees=False))
        assert server.requests[0][2]["messages"][3]["content"] == "Now what?"


@pytest.mark.parametrize(
    "reply, kind, text",
    [
        ((401, {"error": {"message": "bad key"}}, {}), "key", "not accepted"),
        ((404, {"error": {"message": "no such model"}}, {}), "key", "not available"),
        ((429, {"error": {"message": "slow down"}}, {"Retry-After": "9"}), "limit", "slow down"),
        ((429, {"error": {"code": "insufficient_quota", "message": "pay up"}}, {}), "key", "out of credit"),
        ((503, "<html>busy</html>", {}), "network", "having trouble"),
        (["{broken"], "network", "can't be read"),
    ],
)
async def test_errors_are_explained(reply, kind, text):
    with ModelServer(reply) as server:
        with pytest.raises(BrainError, match=text) as error:
            await ask(make_brain("openai", "k", url=server.url))
    assert error.value.kind == kind
    if text == "slow down":
        assert error.value.retry_after == 9


async def test_unreachable_server():
    with pytest.raises(BrainError, match="Can't reach"):
        await ask(make_brain("local", "", "m", url="http://127.0.0.1:9/v1"))


async def test_trying_out_a_model(monkeypatch):
    monkeypatch.setattr("esger.brains.check.random.randint", lambda a, b: 482)
    with ModelServer("482", "I see no image", (401, "nope", {}), "ready") as server:
        seeing = make_brain("local", "", "m", url=server.url)
        ok, message = await check(seeing)
        assert ok and "It works" in message
        ok, message = await check(seeing)
        assert not ok and "can't read pictures" in message
        ok, message = await check(seeing)
        assert not ok and "not accepted" in message
        await seeing.close()
        blind = make_brain("local", "", "m", url=server.url, sees=False)
        assert (await check(blind))[0]
        await blind.close()
