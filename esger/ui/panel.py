"""The small panel at the top of the screen: type or speak here, watch the status, stop, answer."""

from __future__ import annotations

import math
import time

from PySide6.QtCore import QEasingCurve, QPointF, QPropertyAnimation, QRectF, QSize, Qt, QTimer, Signal
from PySide6.QtGui import (
    QColor,
    QCursor,
    QGuiApplication,
    QIcon,
    QKeyEvent,
    QLinearGradient,
    QPainter,
    QPainterPath,
    QPen,
)
from PySide6.QtWidgets import (
    QGraphicsOpacityEffect,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QPushButton,
    QTextBrowser,
    QVBoxLayout,
    QWidget,
)

from ..safety import REVIEW, Check
from . import theme as t

WIDTH = 540
SHADOW = 18
YES = {
    "yes",
    "y",
    "yeah",
    "yep",
    "yes please",
    "ok",
    "okay",
    "sure",
    "do it",
    "go ahead",
    "yes go ahead",
    "yes, go ahead",
}
YES |= {"haan", "ha", "han", "ji haan", "theek hai", "kar do", "हाँ", "हां", "जी हाँ", "जी हां", "ठीक है", "कर दो"}
NO = {"no", "n", "nope", "don't", "dont", "do not", "no thanks", "stop", "cancel", "wait"}
NO |= {"nahi", "nahin", "mat karo", "ruko", "नहीं", "मत करो", "रुको"}
YES |= {
    "sí",
    "si",
    "vale",
    "claro",
    "hazlo",
    "adelante",
    "por supuesto",
    "oui",
    "ouais",
    "allez-y",
    "vas-y",
    "bien sûr",
    "bien sur",
    "d'accord",
    "daccord",
    "ja",
    "klar",
    "gern",
    "gerne",
    "mach",
    "mach das",
    "los geht's",
    "ja bitte",
    "sim",
    "pode",
    "podes",
    "vai",
    "faz",
    "faz isso",
    "pode ir",
    "com certeza",
    "sì",
    "certo",
    "va bene",
    "fallo",
    "prego",
    "نعم",
    "حسنا",
    "حسناً",
    "افعل",
    "تفضل",
    "да",
    "конечно",
    "давай",
    "хорошо",
    "делай",
    "はい",
    "うん",
    "お願い",
    "やって",
    "いいよ",
    "네",
    "예",
    "좋아",
    "해",
    "하세요",
    "是",
    "好",
    "好的",
    "可以",
    "做吧",
    "হ্যাঁ",
    "হ",
    "ঠিক আছে",
    "করো",
    "হুম",
    "ஆம்",
    "சரி",
    "செய்",
    "செய்யுங்கள்",
    "అవును",
    "సరే",
    "చేయి",
    "చేయండి",
}
NO |= {
    "no",
    "n",
    "nope",
    "don't",
    "dont",
    "do not",
    "no thanks",
    "stop",
    "cancel",
    "wait",
    "no gracias",
    "para",
    "detente",
    "espera",
    "no lo hagas",
    "non",
    "arrête",
    "arrete",
    "attends",
    "nein",
    "stopp",
    "warte",
    "nicht",
    "mach nicht",
    "não",
    "nao",
    "não faça",
    "nao faca",
    "ferma",
    "fermati",
    "aspetta",
    "annulla",
    "لا",
    "توقف",
    "انتظر",
    "إلغاء",
    "нет",
    "стоп",
    "жди",
    "отмена",
    "не делай",
    "いいえ",
    "待って",
    "止めて",
    "キャンセル",
    "아니요",
    "아니",
    "기다려",
    "취소",
    "하지마",
    "不",
    "不要",
    "等一下",
    "取消",
    "停",
    "না",
    "থামাও",
    "অপেক্ষা",
    "বাতিল",
    "কোরো না",
    "வேண்டாம்",
    "நிறுத்து",
    "காத்திரு",
    "ரத்து",
    "వద్దు",
    "ఆపు",
    "వేచి ఉండు",
    "రద్దు",
}


class Orb(QWidget):
    """The Esger logo tile, wearing the state: a turning ring while busy, a pulse while
    waiting for you, sonar rings while the microphone is listening, bars when paused."""

    def __init__(self) -> None:
        super().__init__()
        self.setFixedSize(30, 30)
        self.mode = "idle"
        self._timer = QTimer(self, interval=16, timeout=self.update)
        self._moving = t.animations_on()

    def set_mode(self, mode: str) -> None:
        self.mode = mode
        if mode in ("busy", "waiting", "hearing") and self._moving:
            self._timer.start()
        else:
            self._timer.stop()
        self.update()

    def paintEvent(self, _event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        now = time.monotonic()
        center = self.rect().center()
        if self.mode == "hearing":
            # sonar: two rings expanding and fading from the logo while it listens
            for offset in (0.0, 0.5):
                frac = (now * 0.7 + offset) % 1.0
                radius = 11 + frac * 5
                p.setPen(QPen(t.faded(t.ACCENT, int(140 * (1 - frac))), 1.6))
                p.drawEllipse(center, radius, radius)
        if self.mode == "busy":
            box = QRectF(2, 2, 26, 26)
            p.setPen(QPen(t.faded(t.ACCENT, 70), 2.4))
            p.drawEllipse(box)
            p.setPen(QPen(t.ACCENT, 2.4, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
            p.drawArc(box, int(-now * 420 % 360 * 16), 100 * 16)
        elif self.mode == "waiting":
            glow = 0.5 + 0.5 * math.sin(now * 5) if self._moving else 1
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(t.faded(t.ACCENT, int(50 + 50 * glow)))
            p.drawEllipse(center, 14, 14)
        # the logo tile itself: dark rounded square, accent ring, accent dot
        tile = QRectF(6, 6, 18, 18)
        p.setBrush(t.RAISED)
        p.setPen(QPen(QColor(255, 255, 255, 40)))
        p.drawRoundedRect(tile, 5, 5)
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.setPen(QPen(t.ACCENT, 2.0))
        p.drawEllipse(QRectF(10.6, 10.6, 8.8, 8.8))
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(t.ACCENT)
        p.drawEllipse(QRectF(12.9, 12.9, 4.2, 4.2))
        if self.mode == "paused":
            p.setBrush(t.TEXT)
            p.drawRoundedRect(QRectF(11.4, 10.2, 2.8, 9.6), 1.2, 1.2)
            p.drawRoundedRect(QRectF(15.8, 10.2, 2.8, 9.6), 1.2, 1.2)


class Countdown(QWidget):
    def __init__(self) -> None:
        super().__init__()
        self.setFixedHeight(4)
        self.left = 1.0

    def paintEvent(self, _event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(255, 255, 255, 30))
        p.drawRoundedRect(self.rect(), 2, 2)
        p.setBrush(t.ACCENT)
        p.drawRoundedRect(QRectF(0, 0, self.width() * self.left, 4), 2, 2)


class Reply(QTextBrowser):
    """Selectable text that is as tall as it needs to be, up to a limit."""

    def __init__(self) -> None:
        super().__init__()
        self.setFrameStyle(0)
        self.setOpenExternalLinks(True)
        self.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.setStyleSheet("background: transparent; border: none; padding: 0;")
        self.setFont(t.font(15))
        self.document().setDocumentMargin(0)
        self.lines: list[str] = []

    def add(self, text: str) -> None:
        self.lines.append(text)
        joined = "\n\n".join(self.lines)
        self.setPlainText(joined)
        self.setAccessibleName(joined)  # Qt gives no text pattern for this widget; assistive tools read the name
        self.document().setTextWidth(self.width())
        self.setFixedHeight(min(300, math.ceil(self.document().size().height()) + 2))
        self.verticalScrollBar().setValue(self.verticalScrollBar().maximum())

    def reset(self) -> None:
        self.lines.clear()
        self.clear()
        self.setAccessibleName("")


class Panel(QWidget):
    submitted = Signal(str)
    stopped = Signal()
    mic_toggled = Signal(bool)
    settings_wanted = Signal()
    composing = Signal()  # the user is in the middle of typing a message
    dismissed = Signal()  # the user closed the reply
    close_wanted = Signal()  # the user clicked the panel's cross
    dictation_ready = Signal()  # dictated words stopped changing; send the text in the box
    dictation_silent = Signal()  # dictation was asked for, but no words arrived in the box
    dictation_cancelled = Signal()  # Esc pressed while dictating: stop the hands-free loop too

    def __init__(self, review_seconds: float = 4) -> None:
        flags = Qt.WindowType.Tool | Qt.WindowType.FramelessWindowHint | Qt.WindowType.WindowStaysOnTopHint
        super().__init__(None, flags | Qt.WindowType.NoDropShadowWindowHint)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.setWindowTitle("Esger")
        self.setWindowIcon(QIcon(t.logo_pixmap(64)))
        self.setStyleSheet(t.STYLE)
        self.review_seconds = review_seconds
        self.busy = False
        self.pinned = False  # there are drawings on screen; the reply stays until the user closes it
        self.closed_by_user = False  # closed with the cross; a late "Stopped." must not pop it back open
        self.dictating = False  # Windows dictation is typing into the box; send it when it pauses
        self.hearing = False  # the built-in Windows recognizer is listening (not dictation)
        self._ignore_escape = False  # swallow the Esc sent to stop Windows dictation
        self._answer = None
        self._ends = 0.0
        self._prompt = "What should I do?"

        self.orb = Orb()
        self.input = QLineEdit()
        self.input.setFont(t.font(16))
        self.input.setStyleSheet(
            f"background: transparent; border: none; padding: 0; placeholder-text-color: {t.MUTED.name()};"
        )
        self.input.setAccessibleName("Tell Esger what to do")
        self.input.returnPressed.connect(self._submit)
        self._dictation_timer = QTimer(self, interval=2000, singleShot=True, timeout=self._dictation_done)
        self._dictation_watch = QTimer(self, interval=6000, singleShot=True, timeout=self._dictation_silent)
        self.input.textChanged.connect(self._dictation_changed)
        self.mic = t.IconButton("mic", "Speak to Esger")
        self.mic.setCheckable(True)
        self.mic.toggled.connect(self._mic)
        self.menu = t.IconButton("menu", "Settings")
        self.menu.clicked.connect(self.settings_wanted)
        self.stop = QPushButton("Stop")
        self.stop.setFont(t.font(14, True))
        self.stop.setToolTip("Stop now (or press Esc twice, from anywhere)")
        self.stop.setStyleSheet("padding: 6px 14px; border-radius: 10px;")
        self.stop.setCursor(Qt.CursorShape.PointingHandCursor)
        self.stop.clicked.connect(self.stopped)
        self.stop.hide()
        self.close_button = t.IconButton("close", "Close panel")
        self.close_button.clicked.connect(self._close_window)

        bar = QHBoxLayout()
        bar.setContentsMargins(16, 10, 10, 10)
        bar.setSpacing(8)
        bar.addWidget(self.orb)
        bar.addSpacing(4)
        bar.addWidget(self.input, 1)
        bar.addWidget(self.mic)
        bar.addWidget(self.menu)
        bar.addWidget(self.stop)
        bar.addWidget(self.close_button)

        self.heard = QLabel()
        self.heard.setFont(t.font(13))
        self.heard.setStyleSheet(f"color: {t.MUTED.name()};")
        self.heard.setWordWrap(True)
        self.reply = Reply()
        self.reply.setAccessibleName("Reply")
        self.close_reply = t.IconButton("close", "Close reply")
        self.close_reply.clicked.connect(self._dismiss)
        inner = WIDTH - 52 - 20
        self.heard.setFixedWidth(inner - 36)
        self.reply.setFixedWidth(inner - 36)
        texts = QVBoxLayout()
        texts.setSpacing(6)
        texts.addWidget(self.heard)
        texts.addWidget(self.reply)
        row = QHBoxLayout()
        row.setSpacing(4)
        row.addLayout(texts, 1)
        row.addWidget(self.close_reply, 0, Qt.AlignmentFlag.AlignTop)
        self.answer_box = QWidget()
        self.answer_box.setLayout(row)
        row.setContentsMargins(0, 0, 0, 0)

        self.question = QLabel()
        self.question.setFont(t.font(15, True))
        self.question.setWordWrap(True)
        self.question.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
        self.question.setFixedWidth(inner)
        self.countdown = Countdown()
        self.no = QPushButton("Don't")
        self.yes = QPushButton("Go ahead")
        self.yes.setProperty("main", True)
        for button, answer in ((self.no, False), (self.yes, True)):
            button.setFont(t.font(14, answer))
            button.setCursor(Qt.CursorShape.PointingHandCursor)
            button.clicked.connect(lambda _=False, a=answer: self._decide(a))
        buttons = QHBoxLayout()
        buttons.addStretch(1)
        buttons.addWidget(self.no)
        buttons.addWidget(self.yes)
        decision = QVBoxLayout()
        decision.setContentsMargins(0, 0, 0, 0)
        decision.setSpacing(12)
        decision.addWidget(self.question)
        decision.addWidget(self.countdown)
        decision.addLayout(buttons)
        self.decision_box = QWidget()
        self.decision_box.setLayout(decision)

        cards = QVBoxLayout()
        cards.setContentsMargins(52, 2, 20, 16)
        cards.setSpacing(14)
        cards.addWidget(self.answer_box)
        cards.addWidget(self.decision_box)
        self.cards = QWidget()
        self.cards.setLayout(cards)
        self._fade_effect = QGraphicsOpacityEffect(self)
        self._fade_anim = QPropertyAnimation(self._fade_effect, b"opacity", self)
        self._fade_anim.setDuration(170)
        self._fade_anim.setEasingCurve(QEasingCurve.Type.OutCubic)
        self._cards_effect = QGraphicsOpacityEffect(self.cards)
        self._cards_anim = QPropertyAnimation(self._cards_effect, b"opacity", self.cards)
        self._cards_anim.setDuration(220)
        self._cards_anim.setEasingCurve(QEasingCurve.Type.OutCubic)

        outer = QVBoxLayout(self)
        outer.setContentsMargins(SHADOW, SHADOW, SHADOW, SHADOW)
        outer.setSpacing(0)
        outer.addLayout(bar)
        outer.addWidget(self.cards)
        self.setFixedWidth(WIDTH + 2 * SHADOW)
        for part in (self.heard, self.reply, self.answer_box, self.decision_box, self.cards):
            part.hide()

        self._ticker = QTimer(self, interval=33, timeout=self._tick)
        self._typing = QTimer(self, interval=300, timeout=self._still_composing)
        self._typing.start()
        self._tidy = QTimer(self, singleShot=True, timeout=self._maybe_dismiss)
        self.set_state("idle")
        self._fit()

    # -- what the agent reports ------------------------------------------------------------

    def set_state(self, name: str, detail: str = "") -> None:
        busy = name != "idle"
        if busy != self.busy:
            self.busy = busy
            self.stop.setVisible(busy)
            self.menu.setVisible(not busy)
        if name == "idle":
            self._prompt = "Your answer" if detail == "ask" else "What should I do?"
            self.withdraw()
            if detail == "done" and len(" ".join(self.reply.lines)) < 90:
                self._tidy.start(9000)
        elif name in ("looking", "thinking"):
            self._prompt = "Thinking"
        elif name == "paused":
            self._prompt = "Paused while you use the PC"
        elif detail:
            self._prompt = detail
        self.orb.set_mode({"idle": "idle", "paused": "paused", "waiting": "waiting"}.get(name, "busy"))
        self._show_prompt()

    def _show_prompt(self) -> None:
        width = max(80, self.input.width() - 12)
        self.input.setPlaceholderText(
            self.input.fontMetrics().elidedText(self._prompt, Qt.TextElideMode.ElideRight, width)
        )

    def _fade_cards(self) -> None:
        if not t.animations_on():
            self._cards_effect.setOpacity(1.0)
            return
        self._cards_anim.stop()
        self._cards_effect.setOpacity(0.35)
        self._cards_anim.setStartValue(0.35)
        self._cards_anim.setEndValue(1.0)
        self._cards_anim.start()

    def add_line(self, kind: str, text: str) -> None:
        was_hidden = self.cards.isHidden()
        self._tidy.stop()
        if kind == "heard":
            self.heard.setText(f"You said: {text}")
            self.heard.show()
        else:
            self.reply.add(text)
            self.reply.show()
        self.answer_box.show()
        self._fit()
        if was_hidden:
            self._fade_cards()

    def new_request(self) -> None:
        self.reply.reset()
        self.heard.hide()
        self.reply.hide()
        self.answer_box.hide()
        self._fit()

    # -- questions -------------------------------------------------------------------------

    def ask(self, check: Check, answer) -> None:
        """Show a question. `answer` is called once with True or False."""
        self._answer = answer
        review = check.level == REVIEW
        self.question.setText(check.question)
        self.yes.setText("Do it now" if review else "Go ahead")
        self.countdown.setVisible(review)
        self.countdown.left = 1.0
        self._ends = time.monotonic() + self.review_seconds if review else 0
        if review:
            self._ticker.start()
        self._prompt = f"Going ahead in {round(self.review_seconds)} s" if review else "Waiting for you"
        self._show_prompt()
        was_hidden = self.cards.isHidden()
        self.decision_box.show()
        self._fit()
        if was_hidden:
            self._fade_cards()
        if not self.isVisible():
            self.appear(activate=False)

    @property
    def asking(self) -> bool:
        return self._answer is not None

    def answer(self, text: str) -> bool:
        """Take a typed or spoken yes or no. False if it was neither."""
        word = " ".join(text.lower().strip(" .!,।").split())
        if not self._answer or (word not in YES and word not in NO):
            return False
        self._decide(word in YES)
        return True

    def withdraw(self) -> None:
        """The question no longer matters."""
        self._answer = None
        self._ticker.stop()
        if not self.decision_box.isHidden():
            self.decision_box.hide()
            self._fit()

    def _tick(self) -> None:
        left = self._ends - time.monotonic()
        self.countdown.left = max(0.0, left / self.review_seconds)
        self.countdown.update()
        self._prompt = f"Going ahead in {max(1, math.ceil(left))} s"
        self._show_prompt()
        if left <= 0:
            self._decide(True)

    def _decide(self, yes: bool) -> None:
        answer = self._answer
        self.withdraw()
        if answer:
            answer(yes)

    # -- the user --------------------------------------------------------------------------

    def _submit(self) -> None:
        text = self.input.text().strip()
        if not text:
            return
        self.input.clear()
        if not self.answer(text):
            self.new_request()
            self.submitted.emit(text)

    def _mic(self, on: bool) -> None:
        self.mic.set_label("Stop listening" if on else "Speak to Esger")
        self.mic_toggled.emit(on)

    def dictation(self, on: bool) -> None:
        """Windows dictation is typing into the box; once the words stop changing, they are sent."""
        self.dictating = on
        if on and not self.busy:
            self.orb.set_mode("hearing")
        elif not on and self.orb.mode == "hearing":
            self.orb.set_mode("busy" if self.busy else "idle")
        if on:
            self._dictation_watch.start()  # if no words arrive, Windows may not have started listening
            if self.input.text().strip():
                self._dictation_timer.start()
        else:
            self._dictation_timer.stop()
            self._dictation_watch.stop()

    def set_hearing(self, on: bool) -> None:
        """True while the built-in Windows recognizer listens; Esc stops it like dictation."""
        self.hearing = on
        if on and not self.busy:
            self.orb.set_mode("hearing")
        elif not on and self.orb.mode == "hearing":
            self.orb.set_mode("busy" if self.busy else "idle")

    def ignore_escape(self) -> None:
        """Swallow the next Esc key event: the one sent to stop Windows dictation, not a real request to close."""
        self._ignore_escape = True
        QTimer.singleShot(300, lambda: setattr(self, "_ignore_escape", False))

    def _dictation_changed(self, text: str) -> None:
        if self.dictating and text.strip():
            self._dictation_watch.stop()
            self._dictation_timer.start()  # restart: send only after a pause in the words
        else:
            self._dictation_timer.stop()

    def _dictation_done(self) -> None:
        if self.dictating and self.input.text().strip():
            self.dictation_ready.emit()

    def _dictation_silent(self) -> None:
        if self.dictating and not self.input.text().strip():
            self.dictation_silent.emit()

    def set_level(self, level: float) -> None:
        if abs(level - self.mic.level) > 0.03:
            self.mic.level = level
            self.mic.update()

    def _still_composing(self) -> None:
        if self.input.hasFocus() and self.input.text():
            self.composing.emit()

    def _dismiss(self) -> None:
        self.new_request()
        self.dismissed.emit()

    def _close_window(self) -> None:
        self.closed_by_user = True
        self._dismiss()
        self.close_wanted.emit()  # before hiding, so dictation can be stopped while the panel has focus
        self.hide()

    def _maybe_dismiss(self) -> None:
        if self.busy or self.pinned:
            return
        if self.underMouse():
            self._tidy.start(2000)
        else:
            self._dismiss()

    def keyPressEvent(self, event: QKeyEvent) -> None:
        if event.key() == Qt.Key.Key_Escape and self._ignore_escape:
            self._ignore_escape = False
            return
        if event.key() == Qt.Key.Key_Escape and not self.busy:
            if self.dictating or self.hearing:
                self.dictation_cancelled.emit()
            self.dictation(False)
            self.set_hearing(False)
            if self.input.text():
                self.input.clear()
            else:
                self._dismiss()
                self.hide()
        else:
            super().keyPressEvent(event)

    def mousePressEvent(self, event) -> None:
        if event.button() == Qt.MouseButton.LeftButton and self.windowHandle():
            self.windowHandle().startSystemMove()

    # -- showing ---------------------------------------------------------------------------

    def appear(self, activate: bool = True) -> None:
        self.closed_by_user = False
        if not self.isVisible():
            screen = QGuiApplication.screenAt(QCursor.pos()) or QGuiApplication.primaryScreen()
            area = screen.availableGeometry()
            self.move(area.center().x() - self.width() // 2, area.top() + 10 - SHADOW)
            self.show()
        self.raise_()
        if activate:
            self.activateWindow()
            self.input.setFocus()

    def toggle(self) -> None:
        """The global shortcut."""
        if self.isVisible() and self.isActiveWindow():
            self.hide()
        else:
            self.appear()

    def showEvent(self, event) -> None:
        super().showEvent(event)
        t.hide_from_capture(self)
        if t.animations_on():
            self._fade_anim.stop()
            self._fade_effect.setOpacity(0.0)
            self._fade_anim.setStartValue(0.0)
            self._fade_anim.setEndValue(1.0)
            self._fade_anim.start()
        else:
            self._fade_effect.setOpacity(1.0)
        self._show_prompt()

    def hideEvent(self, event) -> None:
        self._fade_anim.stop()
        self._fade_effect.setOpacity(1.0)
        super().hideEvent(event)

    def resizeEvent(self, event) -> None:
        super().resizeEvent(event)
        self._show_prompt()

    def _fit(self) -> None:
        self.cards.setVisible(not (self.answer_box.isHidden() and self.decision_box.isHidden()))
        self.layout().activate()
        self.setFixedHeight(self.layout().sizeHint().height())

    def sizeHint(self) -> QSize:
        return QSize(WIDTH + 2 * SHADOW, 52 + 2 * SHADOW)

    def paintEvent(self, _event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        body = QRectF(self.rect()).adjusted(SHADOW, SHADOW, -SHADOW, -SHADOW)
        p.setPen(Qt.PenStyle.NoPen)
        for i in range(SHADOW, 0, -2):
            p.setBrush(QColor(0, 0, 0, round(13 * (1 - i / SHADOW) ** 1.6) + 1))
            p.drawRoundedRect(body.adjusted(-i, -i + 4, i, i + 2), 18 + i, 18 + i)
        p.setBrush(t.INK)
        p.setPen(QPen(QColor(255, 255, 255, 38), 1))
        p.drawRoundedRect(body.adjusted(0.5, 0.5, -0.5, -0.5), 18, 18)
        p.save()
        clip = QPainterPath()
        clip.addRoundedRect(body.adjusted(0.5, 0.5, -0.5, -0.5), 18, 18)
        p.setClipPath(clip)
        glow = QLinearGradient(body.topLeft(), QPointF(body.left(), body.top() + 30))
        glow.setColorAt(0, t.faded(t.ACCENT, 44))
        glow.setColorAt(1, t.faded(t.ACCENT, 0))
        p.setPen(Qt.PenStyle.NoPen)
        p.fillRect(QRectF(body.left(), body.top(), body.width(), 30), glow)
        p.restore()
