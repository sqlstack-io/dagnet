"""Check setup, injection diagnostics and teardown through the public hook boundary."""

import importlib
import sys
from pathlib import Path

import pytest

from dagnet.provider.classes.provider import Provider
from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.exceptions import ProviderInjectionError
from dagnet.provider.main.runtime import invoke_with_providers
from dagnet.python_nodes.main.apply_hook import apply_hook
from tests.e2e.src.dagnet.provider._test_types import HookCase, InjectionCase


class MarkerProvider(Provider):
    events: list[str] = []

    def setup(self, ctx: object) -> None:
        self.events.append("setup")

    def teardown(self) -> None:
        self.events.append("teardown")


class OtherProvider(Provider):
    pass


@pytest.mark.parametrize(
    "test_case",
    [HookCase(stage, ("setup", stage, "teardown")) for stage in ("pre", "post")],
    ids=lambda case: case.description,
)
def test_given_a_failing_hook_when_injected_then_teardown_runs_once(test_case: HookCase) -> None:
    provider: MarkerProvider = MarkerProvider()

    def hook(ctx: str, marker_provider: MarkerProvider) -> None:
        marker_provider.events.append(ctx)
        raise RuntimeError("hook rejected orders")

    with (
        pytest.raises(RuntimeError, match="hook rejected orders"),
        ProviderSession({"marker_provider": provider}) as session,
    ):
        invoke_with_providers(
            function=apply_hook(function=hook),
            context=test_case.description,
            providers=session.providers,
        )
    assert tuple(provider.events) == test_case.expected_events


@pytest.mark.parametrize(
    "test_case",
    [HookCase("untyped", ("setup", "pre", "post", "teardown"))],
    ids=lambda case: case.description,
)
def test_given_untyped_hooks_when_injected_then_both_share_the_provider(
    test_case: HookCase,
) -> None:
    provider: MarkerProvider = MarkerProvider()

    with ProviderSession({"marker_provider": provider}) as session:
        for phase in ("pre", "post"):
            invoke_with_providers(
                function=lambda ctx, marker_provider: marker_provider.events.append(ctx),
                context=phase,
                providers=session.providers,
            )
    assert tuple(provider.events) == test_case.expected_events


@pytest.mark.parametrize(
    "test_case",
    [
        InjectionCase("provider", "marker_provider", "conflicts with provider injection"),
        InjectionCase("ctx", "ctx", "conflicts with reserved context"),
        InjectionCase("context", "context", "conflicts with reserved context"),
        InjectionCase("_ctx", "_ctx", "conflicts with reserved context"),
        InjectionCase("hook_context", "hook_context", "conflicts with reserved context"),
    ],
    ids=lambda case: case.description,
)
def test_given_an_explicit_hook_argument_when_reserved_then_the_hook_cannot_run(
    test_case: InjectionCase,
) -> None:
    with (
        ProviderSession({"marker_provider": MarkerProvider()}) as session,
        pytest.raises(ProviderInjectionError, match=test_case.expected_value) as error,
    ):
        invoke_with_providers(
            function=lambda ctx, context, _ctx, hook_context, marker_provider: pytest.fail(
                "ran hook"
            ),
            context="orders",
            providers=session.providers,
            supplied_kwargs={test_case.parameter: 42},
        )
    assert f"Hook argument '{test_case.parameter}'" in str(error.value)


@pytest.mark.parametrize(
    "test_case",
    [
        InjectionCase(
            "wrong class",
            "marker_provider",
            "Provider parameter 'marker_provider' expected OtherProvider",
        )
    ],
    ids=lambda case: case.description,
)
def test_given_a_wrong_annotation_when_injected_then_the_error_names_both_classes(
    test_case: InjectionCase,
) -> None:
    def hook(marker_provider: OtherProvider) -> None:
        pytest.fail("ran hook")

    with (
        ProviderSession({test_case.parameter: MarkerProvider()}) as session,
        pytest.raises(ProviderInjectionError, match=test_case.expected_value) as error,
    ):
        invoke_with_providers(function=hook, context=None, providers=session.providers)
    assert "is MarkerProvider" in str(error.value)


@pytest.mark.parametrize(
    "test_case",
    [
        InjectionCase(
            "same source",
            "marker_provider",
            "annotated with MarkerProvider imported as 'alias_marker'",
        )
    ],
    ids=lambda case: case.description,
)
def test_given_an_alias_import_when_injected_then_the_error_identifies_both_imports(
    test_case: InjectionCase, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source: Path = tmp_path / "marker.py"
    source.write_text(
        "from dagnet.provider.classes.provider import Provider\nclass MarkerProvider(Provider): pass\ndef hook(marker_provider: MarkerProvider): raise AssertionError\n"
    )
    (tmp_path / "alias_marker.py").symlink_to(source)
    monkeypatch.syspath_prepend(str(tmp_path))
    try:
        provider: Provider = importlib.import_module("marker").MarkerProvider()
        with (
            ProviderSession({test_case.parameter: provider}) as session,
            pytest.raises(ProviderInjectionError, match=test_case.expected_value) as error,
        ):
            invoke_with_providers(
                function=importlib.import_module("alias_marker").hook,
                context=None,
                providers=session.providers,
            )
        assert "discovered as marker.MarkerProvider" in str(error.value)
    finally:
        sys.modules.pop("alias_marker", None)
        sys.modules.pop("marker", None)
