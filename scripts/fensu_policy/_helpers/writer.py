"""Ignore comments, literals and test modules when inspecting live Rust code."""

import re

from scripts.fensu_policy.constants import (
    BRACE_OPEN,
    BRACE_CLOSE,
    REMOVED_CODE,
    RUST_LITERAL_PATTERN,
    RUST_TEST_MODULE_PATTERN,
    WRITER_ACCESS_PATTERN,
)

_WRITER_ACCESS: re.Pattern[str] = re.compile(WRITER_ACCESS_PATTERN)
_LEXEMES: re.Pattern[str] = re.compile(RUST_LITERAL_PATTERN, re.DOTALL)
_TEST_MODULE: re.Pattern[str] = re.compile(RUST_TEST_MODULE_PATTERN)


def writer_access_lines(*, source: str) -> list[int]:
    return [
        number
        for number, line in enumerate(_code_view(source=source).splitlines(), start=1)
        if _WRITER_ACCESS.search(line)
    ]


def _code_view(*, source: str) -> str:
    """Source with comments and literals blanked and `#[cfg(test)]` modules removed."""

    pieces: list[str] = []
    end: int = 0
    match: re.Match[str]
    for match in _LEXEMES.finditer(source):
        pieces.append(source[end : match.start()])
        pieces.append(_blank(text=match.group(0), fill=" "))
        end = match.end()
    pieces.append(source[end:])
    code: str = "".join(pieces)
    module: re.Match[str] | None = _TEST_MODULE.search(code)
    while module is not None:
        closing: int = _closing(
            text=code, opening=module.end() - 1, pair=(BRACE_OPEN, BRACE_CLOSE)
        )
        removed: str = _blank(
            text=code[module.start() : closing + 1], fill=REMOVED_CODE
        )
        code = code[: module.start()] + removed + code[closing + 1 :]
        module = _TEST_MODULE.search(code, module.start() + len(removed))
    return code


def _blank(*, text: str, fill: str) -> str:
    return "\n".join(fill * len(line) for line in text.split("\n"))


def _closing(*, text: str, opening: int, pair: tuple[str, str]) -> int:
    depth: int = 0
    bracket: re.Match[str]
    for bracket in re.compile(r"[{}]").finditer(text, opening):
        depth += 1 if bracket.group(0) == pair[0] else -1
        if depth == 0:
            return bracket.start()
    return len(text)
