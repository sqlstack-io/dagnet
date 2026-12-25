"""One discovery pass, whose Python-node identities share each object's source facts."""

from __future__ import annotations

from collections.abc import Iterator
from contextlib import contextmanager
from contextvars import Token

from dagnet.python_nodes.classes.identity_pass import IdentityPass
from dagnet.python_nodes.constants import ACTIVE_IDENTITY_PASS


@contextmanager
def identity_pass() -> Iterator[None]:
    """Share source work between the identities built inside; a nested pass joins the outer one."""

    if ACTIVE_IDENTITY_PASS.get() is not None:
        yield
        return
    token: Token[IdentityPass | None] = ACTIVE_IDENTITY_PASS.set(IdentityPass())
    try:
        yield
    finally:
        ACTIVE_IDENTITY_PASS.reset(token)
