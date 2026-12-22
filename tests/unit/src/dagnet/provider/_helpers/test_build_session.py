from __future__ import annotations

from typing import ClassVar

import pytest

from dagnet.provider.classes.provider import Provider
from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.main.session import build_provider_session, provider_session_scope
from dagnet.provider.models import DiscoveredProvider
from tests.unit.src.dagnet.provider._helpers._test_types import (
    BuildProviderSessionTestCase,
)


class RuntimeFreshProvider(Provider):
    provider_name: ClassVar[str] = "runtime_fresh"
    events: ClassVar[list[str]] = []
    instance_ids: ClassVar[list[int]] = []

    def setup(self, ctx: object) -> None:
        self.events.append(f"setup:{ctx}")
        self.instance_ids.append(id(self))

    def teardown(self) -> None:
        self.events.append(f"teardown:{id(self)}")


@pytest.mark.parametrize(
    "test_case",
    [
        BuildProviderSessionTestCase(
            description="builds independent sessions with fresh provider instances",
            provider_name="runtime_fresh",
            expected_first_events=("setup:first",),
            expected_second_events=("setup:first", "setup:second"),
        )
    ],
    ids=lambda case: case.description,
)
def test_given_discovered_providers_when_building_sessions_then_each_session_gets_fresh_instances(
    test_case: BuildProviderSessionTestCase,
) -> None:
    RuntimeFreshProvider.events = []
    RuntimeFreshProvider.instance_ids = []
    settings: RuntimeFreshProvider = RuntimeFreshProvider()
    discovered_provider: DiscoveredProvider = DiscoveredProvider(
        name=test_case.provider_name,
        provider_class=RuntimeFreshProvider,
    )

    first_session: ProviderSession = build_provider_session(
        discovered_providers=(discovered_provider,), setup_context="first"
    )
    second_session: ProviderSession = build_provider_session(
        discovered_providers=(discovered_provider,), setup_context="second"
    )

    first_provider: Provider = first_session.providers[test_case.provider_name]
    assert tuple(RuntimeFreshProvider.events) == test_case.expected_first_events
    second_provider: Provider = second_session.providers[test_case.provider_name]

    assert first_provider is not second_provider
    assert first_provider is not settings
    assert second_provider is not settings
    assert len(set(RuntimeFreshProvider.instance_ids)) == 2
    assert tuple(RuntimeFreshProvider.events) == test_case.expected_second_events


@pytest.mark.parametrize(
    "test_case",
    [
        BuildProviderSessionTestCase(
            description="closing one built session does not teardown another session",
            provider_name="runtime_fresh",
            expected_first_events=("setup:first", "setup:second", "teardown:"),
            expected_second_events=("setup:first", "setup:second", "teardown:", "teardown:"),
        )
    ],
    ids=lambda case: case.description,
)
def test_given_two_built_sessions_when_closing_one_then_other_session_remains_active(
    test_case: BuildProviderSessionTestCase,
) -> None:
    RuntimeFreshProvider.events = []
    RuntimeFreshProvider.instance_ids = []
    discovered_provider: DiscoveredProvider = DiscoveredProvider(
        name=test_case.provider_name,
        provider_class=RuntimeFreshProvider,
    )
    first_session: ProviderSession = build_provider_session(
        discovered_providers=(discovered_provider,), setup_context="first"
    )
    second_session: ProviderSession = build_provider_session(
        discovered_providers=(discovered_provider,), setup_context="second"
    )
    first_session.providers[test_case.provider_name]
    second_session.providers[test_case.provider_name]

    first_session.close()

    first_event_prefixes: tuple[str, ...] = tuple(
        {True: "teardown:", False: event}[event.startswith("teardown:")]
        for event in RuntimeFreshProvider.events
    )
    assert first_event_prefixes == test_case.expected_first_events
    second_session.providers[test_case.provider_name]
    second_session.close()
    second_event_prefixes: tuple[str, ...] = tuple(
        {True: "teardown:", False: event}[event.startswith("teardown:")]
        for event in RuntimeFreshProvider.events
    )
    assert second_event_prefixes == test_case.expected_second_events


@pytest.mark.parametrize(
    "test_case",
    [
        BuildProviderSessionTestCase(
            description="host owns the command session even inside another scope",
            provider_name="runtime_fresh",
            expected_first_events=("setup:host",),
            expected_second_events=("setup:host", "teardown:"),
        )
    ],
    ids=lambda case: case.description,
)
def test_given_host_session_when_matching_then_only_owner_tears_down(
    test_case: BuildProviderSessionTestCase,
) -> None:
    RuntimeFreshProvider.events = []
    providers: tuple[DiscoveredProvider, ...] = (
        DiscoveredProvider(name=test_case.provider_name, provider_class=RuntimeFreshProvider),
    )
    host: ProviderSession = build_provider_session(
        discovered_providers=providers, setup_context="host"
    )
    outer: ProviderSession = build_provider_session(discovered_providers=providers)
    host.hold_open()
    with outer, provider_session_scope(outer):
        with build_provider_session(
            discovered_providers=providers, current_session=lambda: host
        ) as shared:
            assert shared is host
            shared.providers[test_case.provider_name]
        assert build_provider_session(discovered_providers=providers) is outer
        with build_provider_session(discovered_providers=(), current_session=lambda: host) as other:
            assert other.keys() == ()
        with build_provider_session(
            discovered_providers=providers,
            allow_shared=False,
            current_session=lambda: pytest.fail("unexpected lookup"),
        ) as fresh:
            assert fresh is not host and fresh is not outer
    assert tuple(RuntimeFreshProvider.events) == test_case.expected_first_events
    host.release()
    assert (
        *RuntimeFreshProvider.events[:-1],
        RuntimeFreshProvider.events[-1].partition(":")[0] + ":",
    ) == test_case.expected_second_events
