"""Makes training examples for Esger-1.0: a request, what Esger had just asked, and the commands it means.

Every name, text, file and search is made up on the spot, so the network learns to read the words
around them and point at them, not to memorise them.

    python -m training.data            print some examples
"""

from __future__ import annotations

import random
import re
from dataclasses import dataclass

from esger.brains.esger1.commands import COUNTED, SPANS

from .phrasings import HINGLISH_JOINERS, JOINERS, PREFIXES, SUFFIXES, P

APPS = """notepad|calculator|paint|chrome|google chrome|edge|microsoft edge|firefox|brave|word|excel|powerpoint|
outlook|teams|microsoft teams|spotify|whatsapp|telegram|discord|zoom|vs code|visual studio code|file explorer|explorer|
task manager|control panel|settings|camera|photos|snipping tool|clock|calendar|mail|microsoft store|store|vlc|
vlc media player|obs|steam|command prompt|cmd|powershell|terminal|wordpad|sticky notes|onenote|onedrive|skype|slack|
notion|figma|photoshop|blender|android studio|pycharm|sublime text|notepad++|winrar|7zip|itunes|netflix|whiteboard|
voice recorder|media player|maps|weather|news|xbox|copilot|one drive|acrobat reader|adobe reader|zoom meetings""".replace(
    "\n", ""
).split("|")
SITES = """youtube|google|gmail|facebook|instagram|twitter|linkedin|github|amazon|flipkart|wikipedia|netflix|reddit|
stack overflow|chatgpt|google maps|google drive|google docs|google sheets|hotstar|irctc|paytm|whatsapp web|meesho|
myntra|snapchat|pinterest|quora|zomato|swiggy|ola|uber|cricbuzz|google classroom|google translate|canva|yahoo|bing|
duckduckgo|spotify web|twitch|medium|kaggle|leetcode|geeksforgeeks|w3schools|bookmyshow|makemytrip""".replace(
    "\n", ""
).split("|")
FOLDERS = ["downloads", "documents", "desktop", "pictures", "music", "videos", "home"]
NOUNS = """time day year people way man woman thing life child world school state family student group country
problem hand part place case week company system program question work government number night point home water
room mother area money story fact month lot right study book eye job word business issue side kind head house service
friend father power hour game line end member law car city community name president team minute idea body
information back parent face level office door health person art war history party result change morning reason
research girl guy moment air teacher force education report phone laptop screen mouse keyboard file folder
photo video song movie recipe ticket train bus flight hotel market shop price bill rent salary exam class
lesson project meeting appointment doctor hospital medicine milk bread butter egg rice dal flour sugar salt
oil tea coffee juice apple banana mango onion potato tomato vegetable fruit grocery list note letter
paper pen pencil bag shoes shirt dress jeans watch ring gift cake party birthday wedding festival holiday
weather rain sun summer winter monsoon river mountain garden flower tree bird dog cat cow elephant tiger
lion horse fish temple station airport road bridge village town bank account password card cash loan
interest tax insurance policy form document certificate license passport address email message call
network internet website app update battery charger cable speaker headphone camera printer""".split()
ADJECTIVES = """good new first last long great little own other old right big high different small large next early
young important few public bad same able cheap best latest easy hard fast slow hot cold red blue green black
white happy sad beautiful funny scary amazing simple quick healthy tasty fresh ancient modern digital free""".split()
VERBS = """be have do say get make go know take see come think look want give use find tell ask work seem feel try
leave call buy pay send write read open close eat drink cook clean wash learn study play watch listen sing dance
run walk drive fly swim sleep wake start stop build fix check book order visit meet help bring carry move save""".split()
NAMES = """Asha Rahul Priya Amit Neha Vikram Sunita Arjun Pooja Rohan Anjali Deepak Kavita Suresh Ramesh Meena Raj
Simran Karan Isha Nitin Swati Manoj Ritu Sanjay Geeta Aditya Sneha Vivek Shreya John Sara Mike Emma David Maria
Ali Fatima Harpreet Gurpreet Ayesha Imran Lakshmi Venkat Ananya Dev Kiran Tara Om""".split()
ROLES = ["manager", "boss", "teacher", "professor", "team lead", "principal", "client", "landlord"]
CITIES = (
    """Delhi Agra Tundla Firozabad Mumbai Lucknow Kanpur Noida Jaipur Pune Kolkata Chennai Bangalore Hyderabad
Mathura Aligarh Varanasi Prayagraj Meerut Ghaziabad Gurgaon Indore Bhopal Patna Surat Ahmedabad Goa Shimla Manali
London Paris Tokyo Dubai Toronto Sydney""".split()
    + ["New York", "San Francisco", "Greater Noida"]
)
FOODS = ["pizza", "burger", "biryani", "paneer", "dosa", "momos", "noodles", "cake", "sandwich", "thali", "samosa"]
TOPICS = [
    *NOUNS,
    "climate change",
    "machine learning",
    "cricket",
    "space",
    "the moon",
    "india",
    "friendship",
    "my trip",
]
LANGUAGES = ["Hindi", "English", "Spanish", "French", "German", "Urdu", "Tamil", "Bengali", "Japanese"]
EXTENSIONS = ["txt", "docx", "doc", "pdf", "xlsx", "csv", "png", "jpg", "pptx", "py", "md", "json", "html"]
CONTROLS = """OK|Cancel|Submit|Save|Next|Back|Yes|No|Sign in|Sign In|Log in|Login|Sign up|File|Edit|View|Help|Home|
Settings|Search|Download|Upload|Install|Continue|Accept|Accept all|Close|Apply|Add to cart|Buy now|Share|Like|
Subscribe|Reply|New|Open|Print|Refresh|Menu|More|Profile|Account|Gift wrap|Remember me|I agree|Finish|Done|Start|
Play|Pause|Format|Insert|Tools|Window|Options|Advanced|Privacy|Security|Notifications|Skip|Retry|Ignore|Allow|
Block|Deny|Agree|Confirm|Proceed|Checkout|Add|Create|Update|Edit profile|Log out|Sign out|Forward|Attach|Compose|
Inbox|Sent|Drafts|Trash|Recycle Bin|This PC|Run|Stop|Delete|Rename|Properties|Copy link|Select|Filter|Sort|Zoom|
Page|Layout|Design|Review|References|Mailings|Data|Formulas|Slide Show|Animations|Transitions|Draw|Add new""".replace(
    "\n", ""
).split("|")
# Names that are also keys: "press delete" means the key, not a button.
KEY_WORDS = {"delete", "enter", "tab", "escape", "space", "home", "end", "insert", "back", "windows", "shift", "ctrl"}
SECTIONS = ["Privacy", "Terms and Conditions", "Contact Us", "Comments", "Reviews", "About", "FAQ", "Pricing",
            "Downloads", "Settings", "Advanced", "Shipping", "Summary", "Conclusion", "References", "Footer"]  # fmt: skip
FIELDS = ["name", "full name", "first name", "last name", "email", "email address", "username", "phone",
          "phone number", "mobile number", "address", "city", "state", "pin code", "search", "subject", "message",
          "title", "company", "age", "date of birth", "comment", "description", "password", "roll number", "amount"]  # fmt: skip
NUMBER_WORDS = {"two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9, "ten": 10,
                "twelve": 12, "fifteen": 15, "twenty": 20}  # fmt: skip
QUESTION_STARTS = ["who is {x}", "what is {x}", "what are {x}", "how do i {v} a {n}", "why is {x} {a}",
                   "when is {x}", "where is {c}", "how to {v} a {n}", "how much does a {n} cost",
                   "what is the {n} of {c}", "which is the best {n}", "is {x} {a}", "can you eat {n}",
                   "who won the {n} {t}", "how many {n}s are there", "what does {n} mean",
                   "how tall is {x}", "how old is {x}", "who invented the {n}", "when did {x} {v}",
                   "why do we {v}", "how far is {c} from {c2}", "what is the capital of {c}",
                   "which {n} is {a}", "who was {x}", "when was {x} born", "are {n}s {a}"]  # fmt: skip


@dataclass(slots=True)
class Example:
    text: str
    context: str
    program: list[tuple[str, list[tuple[int, int]], int]]  # (command, character spans, count)


def pseudo(r: random.Random) -> str:
    """A word nobody has seen, so that unknown words stay usable."""
    syllables = ["ka", "ra", "mo", "li", "san", "tor", "ve", "nu", "pi", "zen", "qu", "ix", "bel", "dor", "fy", "go",
                 "hu", "ja", "ly", "me", "no", "or", "pa", "ru", "si", "ta", "un", "vi", "wa", "xo", "yo", "za"]  # fmt: skip
    return "".join(r.choice(syllables) for _ in range(r.randint(1, 4)))


def noun(r: random.Random) -> str:
    return pseudo(r) if r.random() < 0.12 else r.choice(NOUNS)


def name(r: random.Random) -> str:
    return pseudo(r).capitalize() if r.random() < 0.15 else r.choice(NAMES)


def city(r: random.Random) -> str:
    return pseudo(r).capitalize() if r.random() < 0.1 else r.choice(CITIES)


def recase(r: random.Random, text: str) -> str:
    roll = r.random()
    if roll < 0.15:
        return text.title()
    if roll < 0.22:
        return text.capitalize()
    return text


def app(r: random.Random) -> str:
    if r.random() < 0.75:
        return recase(r, r.choice(APPS))
    words = [pseudo(r).capitalize() for _ in range(r.choice((1, 1, 2)))]
    return " ".join(words) + r.choice(["", "", " Player", " Studio", " Manager", " Pro", " Editor"])


def site(r: random.Random) -> str:
    return recase(r, r.choice(SITES))


def domain(r: random.Random) -> str:
    base = r.choice([pseudo(r), noun(r), pseudo(r) + noun(r), "google", "youtube", "github"])
    end = r.choice(["com", "com", "com", "in", "org", "io", "net", "co.in", "ai", "dev", "gov.in", "edu"])
    path = "/" + noun(r) if r.random() < 0.15 else ""
    return r.choice(["", "", "", "www."]) + f"{base}.{end}{path}"


def folder(r: random.Random) -> str:
    return recase(r, r.choice(FOLDERS))


def window(r: random.Random) -> str:
    return app(r) if r.random() < 0.85 else recase(r, r.choice(SITES))


def words(r: random.Random, low: int, high: int) -> str:
    bank = [NOUNS, NOUNS, ADJECTIVES, VERBS]
    return " ".join(pseudo(r) if r.random() < 0.05 else r.choice(r.choice(bank)) for _ in range(r.randint(low, high)))


def query(r: random.Random) -> str:
    n, m, a, c = noun(r), noun(r), r.choice(ADJECTIVES), city(r)
    options = [
        f"{n} {m}", f"best {n}s under {r.randint(1, 100) * 500}", f"how to {r.choice(VERBS)} {n}", f"{c} {n}",
        f"{name(r)} {m}", f"{n} recipe", f"{n} and {m}", f"{r.choice(FOODS)} near {c}", f"{c} to {city(r)} trains",
        f"latest {n} news", f"{a} {n}", words(r, 1, 6), f"{n} price in {c}", f"{name(r)} {name(r)}",
        f"{n} and {m} {r.choice(NOUNS)}", f"{c} {r.choice(['hotels', 'map', 'news', 'weather'])}", "cricket score",
        f"{n}", f"{pseudo(r)} {n}", f"{a} {n} for {r.choice(NOUNS)}", f"{r.choice(VERBS)} {n} online",
        f"{m} {r.choice(['tutorial', 'course', 'near me', 'in hindi', 'download', 'meaning'])}",
        f"{n} 20{r.randint(20, 30)}",
    ]  # fmt: skip
    return recase(r, r.choice(options))


def question(r: random.Random) -> str:
    x = r.choice(
        [
            name(r),
            f"the {noun(r)}",
            f"the {r.choice(['prime minister', 'president', 'chief minister'])} of {city(r)}",
            noun(r),
        ]
    )
    return r.choice(QUESTION_STARTS).format(
        x=x, n=noun(r), a=r.choice(ADJECTIVES), v=r.choice(VERBS), c=city(r), c2=city(r), t=r.choice(["cup", "match", "final"])
    )  # fmt: skip


def weather(r: random.Random) -> str:
    return r.choice([
        "weather", f"weather in {city(r)}", "weather today", "weather tomorrow", f"weather of {city(r)}",
        f"weather forecast for {city(r)}", f"temperature in {city(r)}", "weather this week",
    ])  # fmt: skip


def video(r: random.Random) -> str:
    return recase(r, r.choice([
        f"{noun(r)} songs", f"{name(r)} songs", f"{r.choice(ADJECTIVES)} music", "lofi beats", f"{pseudo(r)}",
        f"{noun(r)} tutorial", f"{words(r, 1, 3)}", f"{name(r)} comedy", f"{noun(r)} trailer", f"{city(r)} vlog",
        f"{name(r)} ke gaane", f"{pseudo(r)} song", f"{noun(r)} and {noun(r)}", f"{noun(r)} for {noun(r)}",
    ]))  # fmt: skip


def place(r: random.Random) -> str:
    return r.choice([
        city(r), "the Taj Mahal", f"{noun(r)} near me", "restaurants near me", f"{name(r)} {noun(r)}",
        f"{city(r)} railway station", f"the {noun(r)} in {city(r)}", f"hospitals in {city(r)}", f"{city(r)} airport",
    ])  # fmt: skip


def thing(r: random.Random) -> str:
    return r.choice([noun(r), f"{r.choice(ADJECTIVES)} {noun(r)}s", f"{noun(r)} {noun(r)}", city(r), name(r)])


def sentence(r: random.Random) -> str:
    n, m, v, who = noun(r), noun(r), r.choice(VERBS), name(r)
    at = f"{r.randint(1, 12)}:{r.choice(['00', '15', '30', '45'])}"
    when = r.choice(["tomorrow", "today", "tonight", "on Monday", "at 5", f"at {at}", "next week", "soon"])
    options = [
        f"{r.choice(['hello', 'hi', 'hey', 'dear', 'good morning'])} {who}", f"I will {v} the {n} {when}",
        f"{v} {n} and {m}", f"the {n} is {r.choice(ADJECTIVES)}", f"meeting {when} at {city(r)}",
        f"buy {n}, {m} and {noun(r)}", f"please {v} the {n}", f"{who} will call you {when}", f"happy birthday {who}!",
        f"thank you for the {n}.", f"see you {when}", f"don't forget to {v} the {n}", f"{r.randint(2, 50)} {n}s",
        f"my {n} is {r.randint(100, 99999)}", words(r, 1, 9), "hello world", f"{n}", f"{who.lower()}@{pseudo(r)}.com",
        "I am on the way", f"the train leaves at {at}", f"{v} the {n}", f"call {r.choice(['mom', 'dad', who])} {when}",
        f"open the {n}", f"close the {n} and {v} the {m}", f"{n} - {r.randint(1, 500)} rs", f"₹{r.randint(10, 5000)}",
        f"Dear {who}, I will not be able to come {when}.", f"{n}: {m}", f"{v} {m} {when}", f"can you {v} the {n}?",
        f"search for the {n}", f"I'm {r.choice(ADJECTIVES)}, don't worry", f"remember to save the {n}",
    ]  # fmt: skip
    text = r.choice(options)
    if r.random() < 0.3:
        text = text[0].upper() + text[1:]
    if r.random() < 0.08:
        text += r.choice([" " + sentence(r), ". " + words(r, 1, 8), ", " + words(r, 1, 8)])
    if r.random() < 0.02:
        text += " " + " ".join(words(r, 5, 12) for _ in range(r.randint(3, 8)))  # long dictation
    return text


def filename(r: random.Random) -> str:
    stem = r.choice([noun(r), f"{noun(r)} {noun(r)}", f"{noun(r)}_{noun(r)}", f"{noun(r)}-{r.randint(1, 2030)}",
                     f"{r.choice(ADJECTIVES)} {noun(r)}", name(r), "notes", "todo list", "untitled", pseudo(r),
                     f"{noun(r)} {r.randint(1, 2030)}", f"my {noun(r)}"])  # fmt: skip
    stem = recase(r, stem)
    return stem + f".{r.choice(EXTENSIONS)}" if r.random() < 0.4 else stem


def path(r: random.Random) -> str:
    drive = r.choice("CCCDE")
    user = r.choice([name(r), "runneradmin", "User", "RUNNER~1", "Admin", pseudo(r)])
    temp = f"{pseudo(r)}-{r.randint(0, 99999)}{pseudo(r)}"
    folders = r.choice([
        ["Users", user, r.choice(["Desktop", "Documents", "Downloads"])], ["Users", user],
        ["Users", user, "AppData", "Local", "Temp", temp], ["work"], ["Projects", noun(r)], [noun(r).capitalize()],
    ])  # fmt: skip
    return "\\".join([f"{drive}:", *folders, f"{filename(r).replace('/', '')}.{r.choice(EXTENSIONS)}"])


def a_file(r: random.Random) -> str:
    return f"{r.choice([noun(r), noun(r) + '_' + noun(r), name(r), pseudo(r)])}.{r.choice(EXTENSIONS)}"


def control(r: random.Random) -> str:
    if r.random() < 0.7:
        return recase(r, r.choice(CONTROLS))
    text = r.choice([noun(r), f"{r.choice(VERBS)} {noun(r)}", f"{r.choice(ADJECTIVES)} {noun(r)}", name(r), pseudo(r),
                     f"{noun(r)} {r.randint(1, 20)}", a_file(r), words(r, 2, 3)])  # fmt: skip
    return recase(r, text) if r.random() < 0.6 else text.capitalize()


def field(r: random.Random) -> str:
    return recase(r, noun(r) if r.random() < 0.15 else r.choice(FIELDS))


def value(r: random.Random) -> str:
    return r.choice([
        f"{name(r)} {name(r)}", name(r), f"{name(r).lower()}@{pseudo(r)}.com", f"{r.randint(6000000000, 9999999999)}",
        city(r), f"{r.randint(1, 999999)}", sentence(r), f"{r.randint(1, 28)}/{r.randint(1, 12)}/{r.randint(1970, 2030)}",
        f"{r.randint(1, 200)} {noun(r).capitalize()} Road, {city(r)}", words(r, 1, 4),
    ])  # fmt: skip


def expr(r: random.Random) -> str:
    def number() -> str:
        n = r.choice([r.randint(0, 9), r.randint(10, 99), r.randint(100, 9999), r.randint(10000, 1000000)])
        return f"{n}.{r.randint(1, 99)}" if r.random() < 0.1 else str(n)

    ops = ["+", "-", "*", "/", "x", " plus ", " minus ", " times ", " multiplied by ", " divided by ", " into ", "^"]
    kind = r.random()
    if kind < 0.12:
        return f"{number()}{r.choice(['%', ' percent'])} of {number()}"
    if kind < 0.18:
        return f"({number()} {r.choice('+-')} {number()}) {r.choice('*/')} {number()}"
    op = r.choice(ops)
    text = (
        f"{number()}{op}{number()}"
        if r.random() < 0.3 and not op.startswith(" ")
        else f"{number()} {op.strip()} {number()}"
    )
    if r.random() < 0.2:
        text += f" {r.choice('+-*/')} {number()}"
    return text


def keys(r: random.Random) -> str:
    if r.random() < 0.6:
        mods = r.sample(["ctrl", "shift", "alt", "win", "control", "windows"], r.choice((1, 1, 1, 2)))
        key = r.choice([*"abcdefghijklmnopqrstuvwxyz", *(f"f{n}" for n in range(1, 13)), "tab", "enter", "left", "right", "1", "0", "esc", "delete", "home", "up", "down"])  # fmt: skip
        joiner = r.choice(["+", "+", "+", " ", " + ", "-"])
        text = joiner.join([*mods, key])
    else:
        text = r.choice([*(f"f{n}" for n in range(1, 13)), "tab", "down arrow", "up arrow", "left arrow", "arrow right",
                         "page down", "page up", "space", "spacebar", "backspace", "home", "end", "shift tab",
                         "down", "up", "left", "right", "windows key", "insert", "caps lock", "print screen"])  # fmt: skip
    return text.upper() if r.random() < 0.05 else recase(r, text)


def count(r: random.Random) -> tuple[str, int]:
    kind = r.random()
    if kind < 0.08:
        word, n = r.choice([("twice", 2), ("thrice", 3)])
        return word, n
    if kind < 0.3:
        word = r.choice(list(NUMBER_WORDS))
        n = NUMBER_WORDS[word]
    else:
        n = r.choice([r.randint(2, 5), r.randint(2, 10), r.randint(2, 20)])
        word = str(n)
    return word + r.choice(["", " times", " times", " baar"] if kind < 0.6 else ["", " times"]), n


def role(r: random.Random) -> str:
    return r.choice(ROLES)


FILLERS = {
    "app": app, "site": site, "domain": domain, "folder": folder, "window": window, "query": query,
    "question": question, "weather": weather, "video": video, "place": place, "thing": thing, "text": sentence,
    "filename": filename, "path": path, "file": a_file, "control": control, "field": field, "value": value,
    "expr": expr, "keys": keys, "section": lambda r: r.choice(SECTIONS) if r.random() < 0.7 else control(r),
    "send": lambda r: recase(r, r.choice(["send", "send", "submit", "post", "Send"])),
    # Slots that only make "can't do this" requests varied; nothing points at them.
    "name": name, "topic": lambda r: r.choice(TOPICS), "sentence": sentence, "role": role,
    "leave": lambda r: r.choice(["two days leave", "leave tomorrow", "a raise", "an extension", "sick leave"]),
    "language": lambda r: r.choice(LANGUAGES), "food": lambda r: r.choice(FOODS),
    "things": lambda r: f"{noun(r)}s" if r.random() < 0.7 else f"{r.choice(ADJECTIVES)} {noun(r)}s",
    "vehicle": lambda r: r.choice(["cab", "flight", "train ticket", "bus ticket", "taxi", "auto"]), "city": city,
    "number": lambda r: str(r.randint(1, 500)), "bill": lambda r: r.choice(["electricity", "phone", "water", "gas"]),
    "task": lambda r: f"{r.choice(VERBS)} {noun(r)}",
    "extension": lambda r: r.choice(EXTENSIONS).upper(), "word": noun, "word2": noun,
}  # fmt: skip

_SLOT = re.compile(r"\{(\w+)\}")
# These come with the text itself, so a trailing "please" or "bro" would be typed too.
_FREE = {"text", "value"}
_QUOTABLE = {"text", "query", "filename", "value", "control", "video"}


def typo(r: random.Random, word: str) -> str:
    if len(word) < 3 or not word.isalpha():
        return word
    i = r.randrange(len(word) - 1)
    kind = r.randrange(4)
    if kind == 0:
        return word[:i] + word[i + 1] + word[i] + word[i + 2 :]
    if kind == 1:
        return word[:i] + word[i + 1 :]
    if kind == 2:
        return word[:i] + word[i] + word[i:]
    return word[:i] + r.choice("abcdefghijklmnopqrstuvwxyz") + word[i + 1 :]


def phrase(r: random.Random, key: str, hinglish: bool | None = None) -> tuple[str, list, str]:
    """One command (or a fixed pair) as (text, [(command, spans, count)], the last slot's kind)."""
    template = r.choice(P[key])
    if hinglish is not None:  # keep a sentence in one language
        for _ in range(20):
            if is_hinglish(template) == hinglish:
                break
            template = r.choice(P[key])
    values: dict[str, tuple[int, int]] = {}
    out, last_kind, times = "", "", 1
    parts = _SLOT.split(template)
    for i, part in enumerate(parts):
        if i % 2 == 0:
            if part and r.random() < 0.06:
                pieces = part.split(" ")
                j = r.randrange(len(pieces))
                pieces[j] = typo(r, pieces[j])
                part = " ".join(pieces)
            out += part
            if part.strip():
                last_kind = ""
            continue
        if part == "count":
            text, times = count(r)
            out += text
            last_kind = ""
            continue
        text = FILLERS[part](r)
        quote = ""
        if part in _QUOTABLE and r.random() < 0.07:
            quote = r.choice(['"', "'", "“"])
        closing = {"“": "”"}.get(quote, quote)
        start = len(out) + len(quote)
        out += quote + text + closing
        values[part] = (start, start + len(text))
        last_kind = part
    program = []
    for command in key.split(" ; "):
        intent, *slots = command.split()
        spans = [values[s] for s in slots if s != "count"]
        if intent in SPANS and not spans and SPANS[intent][0]:
            raise ValueError(f"{key}: {template} gives {intent} nothing to point at")
        program.append((intent, spans, times if "count" in slots else 1))
        if "count" in slots and intent not in COUNTED:
            raise ValueError(f"{intent} can't repeat")
    return out, program, last_kind


_HINDI_MARKERS = set(
    """kholo khol karo kar likho likh chalao dikhao badhao ghatao neeche niche upar kya hai zara dabao
naam rakho namaste shukriya dhanyavad ruko jao pe par mein me banao lagao band bandh hatao dhundo aur phir fir baad
agla pichla naya mera meri hua hain baje samay aaj tarikh din kaun ho kaise chhod rehne ruk wapas peeche aage
isko ise ye iska kitna kitne hota bharo badlo le lo sab yaha yahan kaha kahan tak sabse ki ka ke ek""".split()
)


def is_hinglish(text: str) -> bool:
    return bool(set(re.findall(r"[a-z]+", text.lower())) & _HINDI_MARKERS - {"me", "par", "ho", "din", "le", "lo"})


# How often each kind of request comes up. Keys not listed get 1.
WEIGHTS = {
    "OPEN app": 6, "OPEN site": 2.5, "OPEN domain": 1, "OPEN folder": 1.5, "OPEN": 0.4, "FOCUS window": 1.5,
    "CLOSE window": 2.5, "CLOSE_WINDOW": 1.2, "GOOGLE query": 5, "GOOGLE question": 3, "GOOGLE weather": 1,
    "GOOGLE": 0.4, "YOUTUBE video": 3, "MAPS place": 1.5, "IMAGES thing": 1.2, "TYPE text": 5, "TYPE": 0.4,
    "OPEN app ; TYPE text": 2, "OPEN app ; TYPE text ; CLOSE_WINDOW": 2.5, "NOTE text": 1.5, "FILL field value": 3, "SAVE": 1.2, "SAVE_AS filename": 2.5,
    "SAVE_AS path": 1.5, "NAME filename": 0.6, "NAME path": 0.2, "NEW_FOLDER filename": 1, "RENAME filename": 0.8,
    "CLICK control": 6, "CLICK": 0.5, "CLICK send": 0.8, "DOUBLE control": 1.2, "DOUBLE file": 0.4,
    "DOUBLE": 0.2, "RIGHT control": 1.2, "RIGHT file": 0.3, "RIGHT": 0.2, "SHOW control": 2.5,
    "SCROLL_TO section": 1.2, "FIND query": 1.2, "KEYS keys": 2.5, "KEYS keys count": 0.8, "CALC expr": 3,
    "TIME": 0.8, "DATE": 0.8, "HELLO": 1, "THANKS": 0.7, "WHO": 0.8, "HELP": 0.6, "STOP": 0.8, "UNSUPPORTED": 14,
}  # fmt: skip
_CONTEXT_REPLIES = {
    "name": ["NAME filename", "NAME filename", "NAME path"],
    "click": ["CLICK control"],
    "open": ["OPEN app", "OPEN site", "OPEN folder"],
    "type": ["TYPE text"],
    "search": ["GOOGLE query"],
}
# Commands that don't make sense inside a longer request.
_ALONE = {"NAME filename", "NAME path", "HELLO", "THANKS", "WHO", "HELP", "STOP", "OPEN", "GOOGLE", "TYPE",
          "CLICK", "DOUBLE", "RIGHT"}  # fmt: skip
_KEYS = list(P)
_WEIGHT = [WEIGHTS.get(k, 1.0) for k in _KEYS]
_JOINABLE = [k for k in _KEYS if k not in _ALONE]
_JOIN_WEIGHT = [WEIGHTS.get(k, 1.0) * (0.3 if k == "UNSUPPORTED" else 1.0) for k in _JOINABLE]
_AFTER_OPEN = ["TYPE text", "TYPE text", "SAVE_AS filename", "MAXIMIZE", "GOOGLE query", "CLICK control", "NEW_TAB"]
_AFTER_TYPE = ["SAVE_AS filename", "SAVE_AS path", "SAVE", "ENTER", "SELECT_ALL", "COPY", "CLOSE_WINDOW", "CLICK send"]


def _bare_value(r: random.Random, kind: str) -> str:
    return {"click": control, "open": app, "type": sentence, "search": query, "name": filename}[kind](r)


def example(r: random.Random) -> Example:
    context = "none"
    if r.random() < 0.07:
        context = r.choice(list(_CONTEXT_REPLIES))
        if r.random() < 0.65:  # an answer to the question; otherwise the user moved on to something else
            if context != "name" and r.random() < 0.5:
                text = _bare_value(r, context)
                intent = {"click": "CLICK", "open": "OPEN", "type": "TYPE", "search": "GOOGLE"}[context]
                return Example(text, context, [(intent, [(0, len(text))], 1)])
            text, program, _ = phrase(r, r.choice(_CONTEXT_REPLIES[context]))
            return _finish(r, text, program, "", context, noisy=False)

    many = r.choices((1, 2, 3, 4), (0.66, 0.24, 0.08, 0.02))[0]
    if many == 1:
        key = r.choices(_KEYS, _WEIGHT)[0]
        if key in ("NAME filename", "NAME path"):  # only an answer; on its own a bare name could mean anything
            key = "UNSUPPORTED"
        text, program, last = phrase(r, key)
        return _finish(r, text, program, last, context)

    hinglish = r.random() < 0.12
    text, program, previous, last = "", [], "", ""
    for n in range(many):
        key = r.choices(_JOINABLE, _JOIN_WEIGHT)[0]
        if previous.startswith("OPEN") and r.random() < 0.6:
            key = r.choice(_AFTER_OPEN)
        elif previous.startswith("TYPE") and r.random() < 0.6:
            key = r.choice(_AFTER_TYPE)
        part, commands, last = phrase(r, key, hinglish)
        joiner = r.choice(HINGLISH_JOINERS if hinglish else JOINERS) if n else ""
        offset = len(text) + len(joiner)
        text += joiner + part
        program += [(i, [(a + offset, b + offset) for a, b in spans], c) for i, spans, c in commands]
        previous = key
    return _finish(r, text, program, last, context)


def _finish(r: random.Random, text: str, program: list, last: str, context: str, noisy: bool = True) -> Example:
    shift = 0
    if noisy and r.random() < 0.22:
        prefix = r.choice(PREFIXES)
        text, shift = prefix + text, len(prefix)
    if noisy and last not in _FREE and r.random() < 0.12:
        text += r.choice(SUFFIXES)
    if last not in _FREE and r.random() < 0.1:
        text += r.choice(["?", ".", "!", " .", "..."])
    if any(i == "SHOW" for i, _, _ in program) and r.random() < 0.15:
        text += r.choice([". don't click anything", ", don't click", " but don't click it", ". just show me"])
    program = [(i, [(a + shift, b + shift) for a, b in spans], c) for i, spans, c in program]
    roll = r.random()
    if roll < 0.25:
        text = text.lower() if len(text.lower()) == len(text) else text
    elif roll < 0.55:
        text = text[:1].upper() + text[1:]
    return Example(text, context, program)


def main() -> None:
    r = random.Random(1)
    for _ in range(40):
        e = example(r)
        shown = " ; ".join(
            "|".join([i, *(e.text[a:b] for a, b in s), *([f"x{c}"] if c > 1 else [])]) for i, s, c in e.program
        )
        print(f"{e.context if e.context != 'none' else '':6} {e.text!r}\n       -> {shown}")


if __name__ == "__main__":
    main()
