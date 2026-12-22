"""A stand-in for the model providers: remembers what it was sent and streams back what the test wants."""

import json
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class ModelServer:
    """`replies` are (status, body, headers) tuples, lists of SSE events, or plain text for chat completions."""

    def __init__(self, *replies, wait: float = 0) -> None:
        self.replies = list(replies)
        self.requests: list[tuple[str, dict, dict]] = []
        outer = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def do_HEAD(self):
                self.send_response(200)
                self.send_header("Content-Length", "0")
                self.end_headers()

            def do_POST(self):
                raw = self.rfile.read(int(self.headers["Content-Length"]))
                body = json.loads(raw) if raw[:1] == b"{" else {"raw": raw}
                outer.requests.append((self.path, dict(self.headers), body))
                reply = outer.replies.pop(0) if outer.replies else "done Nothing left to do."
                if isinstance(reply, tuple):
                    status, text, headers = reply
                    data = (text if isinstance(text, str) else json.dumps(text)).encode()
                    self.send_response(status)
                    for name, value in {"Content-Length": str(len(data)), **headers}.items():
                        self.send_header(name, value)
                    self.end_headers()
                    self.wfile.write(data)
                    return
                if isinstance(reply, str):
                    pieces = [reply[i : i + 7] for i in range(0, len(reply), 7)]
                    reply = [{"choices": [{"delta": {"content": piece}}]} for piece in pieces] + ["[DONE]"]
                time.sleep(wait)
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.send_header("Transfer-Encoding", "chunked")
                self.end_headers()
                for event in reply:
                    line = event if isinstance(event, str) else json.dumps(event)
                    data = f"data: {line}\n\n".encode()
                    self.wfile.write(f"{len(data):x}\r\n".encode() + data + b"\r\n")
                    self.wfile.flush()
                self.wfile.write(b"0\r\n\r\n")

            def log_message(self, *args): ...

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.url = f"http://127.0.0.1:{self.server.server_port}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.server.shutdown()
        self.server.server_close()
