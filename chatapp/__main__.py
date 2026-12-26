"""Launch OMNIS Chat: `python -m chatapp` (separate from Esger's entry point)."""

from __future__ import annotations

import sys

from PySide6.QtWidgets import QApplication

from chatapp.app import ChatWindow
from chatapp.backend import default_config_path, load_config, make_backend
from chatapp.store import ChatStore, default_store_path


def main(argv: list[str] | None = None) -> int:
    app = QApplication(list(argv) if argv is not None else sys.argv)
    config_path = default_config_path()
    config = load_config(config_path)
    window = ChatWindow(
        ChatStore(default_store_path()),
        backend=make_backend(config),
        config=config,
        config_path=config_path,
    )
    window.show()
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
