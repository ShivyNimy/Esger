"""A window that paints everything itself, so Windows can't tell what is in it. Run by test_windows_eyes.py.

painted.py app <log file>    three pages of buttons; every click is written to the file
painted.py icons <log file>  a row of buttons with only pictures on them
painted.py form <log file>    a box to type in; what is typed is written to the file
painted.py text <text file>  shows the lines of the file, each in the font named in front of it
"""

import ctypes
import sys
import tkinter as tk
from pathlib import Path

ctypes.windll.shcore.SetProcessDpiAwareness(2)
PAGES = {
    "home": ["Play", "Options", "Quit"],
    "Options": ["Graphics", "Sound", "Back"],
    "Sound": ["Music volume", "Effects", "Back"],
}


def app(root: tk.Tk, canvas: tk.Canvas, log: Path) -> None:
    def show(page: str) -> None:
        canvas.delete("all")
        for i, name in enumerate(PAGES[page]):
            y = 120 + 90 * i
            box = canvas.create_rectangle(200, y, 420, y + 44, fill="#2d6cdf", outline="#1b4aa0")
            text = canvas.create_text(310, y + 22, text=name, fill="white", font=("Segoe UI", 12))
            for item in (box, text):
                canvas.tag_bind(item, "<Button-1>", lambda _, n=name: press(n))

    def press(name: str) -> None:
        with log.open("a") as f:
            f.write(name + "\n")
        if name in PAGES:
            show(name)

    show("home")


ICONS = ["Settings", "Search", "Delete", "Home", "Close", "Play"]
IMAGES: list[tk.PhotoImage] = []  # kept alive for good: a PhotoImage with no references goes blank


def icons(canvas: tk.Canvas, log: Path) -> None:
    folder = Path(__file__).parent / "assets" / "icons"
    for i, name in enumerate(ICONS):
        x = 120 + 150 * i
        box = canvas.create_rectangle(x, 140, x + 120, 220, fill="#2d6cdf", outline="#1b4aa0", width=2)
        image = tk.PhotoImage(file=str(folder / f"{name}.ppm"))
        IMAGES.append(image)
        pic = canvas.create_image(x + 60, 180, image=image)
        for item in (box, pic):
            canvas.tag_bind(item, "<Button-1>", lambda _, n=name: log.write_text(log.read_text() + n + "\n"))


def form(root: tk.Tk, canvas: tk.Canvas, log: Path) -> None:
    typed, active = [], []
    box = canvas.create_rectangle(200, 120, 620, 170, fill="white", outline="#777777")
    words = canvas.create_text(216, 145, text="Your name", anchor="w", fill="#666666", font=("Segoe UI", 12))
    canvas.create_text(216, 260, text="Start game", anchor="w", fill="#111111", font=("Segoe UI", 12))
    for item in (box, words):
        canvas.tag_bind(item, "<Button-1>", lambda _: active.append(1))

    def key(event: tk.Event) -> None:
        if active and event.char.isprintable() and event.char:
            typed.append(event.char)
            canvas.itemconfig(words, text="".join(typed), fill="#111111")
            log.write_text("".join(typed), "utf-8")

    root.bind("<Key>", key)


def text(canvas: tk.Canvas, file: Path) -> None:
    for i, line in enumerate(file.read_text("utf-8").splitlines()):
        family, size, front, back, words = line.split("|", 4)
        x, y = 30 + 560 * (i % 2), 20 + 34 * (i // 2)
        canvas.create_rectangle(x - 10, y - 4, x + 520, y + 28, fill=back, outline=back)
        canvas.create_text(x, y + 12, text=words, anchor="w", fill=front, font=(family, int(size)))


root = tk.Tk()
root.title("Painted window")
root.geometry("1160x640+20+20")
canvas = tk.Canvas(root, bg="#f0f0f0", highlightthickness=0)
canvas.pack(fill="both", expand=True)
if sys.argv[1] == "app":
    app(root, canvas, Path(sys.argv[2]))
elif sys.argv[1] == "icons":
    icons(canvas, Path(sys.argv[2]))
elif sys.argv[1] == "form":
    form(root, canvas, Path(sys.argv[2]))
else:
    text(canvas, Path(sys.argv[2]))
root.attributes("-topmost", True)
root.after(200, root.focus_force)
root.mainloop()
