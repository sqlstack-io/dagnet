"""Parse fixed execution limits."""

import re


def execution_limit_seconds(text: str) -> int | None:
    match: re.Match[str] | None = re.fullmatch(
        r"(?:0+y)?(?:0+mo)?(?:([0-9]+)d)?(?:([0-9]+)h)?(?:([0-9]+)m)?(?:([0-9]+)s)?", text.strip()
    )
    if match is None:
        return None
    seconds: int = sum(int(n) * scale for n, scale in zip(match.groups("0"), (86400, 3600, 60, 1)))
    return seconds if 0 < seconds < 2**64 else None
