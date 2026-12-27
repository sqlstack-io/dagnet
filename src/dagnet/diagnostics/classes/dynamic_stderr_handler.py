"""Dynamic stderr logging handler."""

from __future__ import annotations

import logging
import sys


class DynamicStderrHandler(logging.StreamHandler):
    """Stream handler that follows the current stderr."""

    def handle(self, record: logging.LogRecord) -> bool:
        """Emit without the handler lock, which an interrupt can strand."""

        filtered: logging.LogRecord | bool = self.filter(record)
        if not filtered:
            return False
        self.emit(filtered if isinstance(filtered, logging.LogRecord) else record)
        return True

    def emit(self, record: logging.LogRecord) -> None:
        self.stream = sys.stderr
        try:
            text: str = self.format(record) + self.terminator
            self._write(text)
        except RecursionError:
            raise
        except Exception:
            self.handleError(record)

    def _write(self, text: str) -> None:
        self.stream.write(text)
        self.stream.flush()

    def handleError(self, record: logging.LogRecord) -> None:
        """Isolate console failures from the command and avoid recursive fallback logging."""

        _ = record
