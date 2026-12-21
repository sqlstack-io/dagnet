"""Helpers for root-level public API tests."""

from __future__ import annotations

from dagnet.provider.classes.provider import Provider


def construct_provider(provider_cls: type[Provider]) -> Provider:
    return provider_cls()
