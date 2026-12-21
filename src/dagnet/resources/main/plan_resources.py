"""Apply each override as a unit within the selected graph."""

from collections.abc import Callable, Iterable, Mapping
from dataclasses import replace

from dagnet.resources.constants import EXTRA, SELECTOR
from dagnet.resources.exceptions import ResourceError
from dagnet.resources.main._resource_value import resource_value
from dagnet.resources.models import ResourcePlan, Resources


def plan_resources(
    *,
    declarations: Mapping[str, Resources | str | None],
    profiles: dict[str, Resources],
    overrides: Iterable[str],
    select: Callable[[str], set[str]],
) -> dict[str, ResourcePlan]:
    plans: dict[str, ResourcePlan] = {}
    for name, declared in declarations.items():
        if isinstance(declared, str):
            if declared not in profiles:
                raise ResourceError(f"Unknown resource profile for {name}: {declared}")
            declared: Resources = profiles[declared]
        if declared is not None:
            missing: set[str] = declared.required_devices() - declared.devices()
            if missing:
                raise ResourceError(f"{name} needs an amount for {sorted(missing)}")
        plans[name] = ResourcePlan(before=declared, after=declared)
    for override in overrides:
        value, separator, scope = override.partition("@")
        selected: set[str] = set(plans)
        if separator:
            selected &= select(scope) if scope else set()
            if not selected:
                raise ResourceError(f"Unknown resource scope in selection: {scope!r}")
        request: Resources = resource_value(value=value, profiles=profiles)
        applied: bool = False
        for name in sorted(selected):
            plan: ResourcePlan = plans[name]
            if plan.after is None:
                plan.skipped[override] = "No resources declared"
                continue
            absent: set[str] = request.required_devices() - plan.after.devices()
            if absent:
                plan.skipped[override] = f"Not requested: {', '.join(sorted(absent))}"
                continue
            plans[name] = replace(plan, after=_merge(base=plan.after, request=request))
            plan.applied.append(override)
            applied = True
        if not applied:
            raise ResourceError(
                f"Resource override applied to no selected asset: {override}"
            )
    return plans


def _merge(*, base: Resources, request: Resources) -> Resources:
    return Resources.model_validate(
        {
            **base.model_dump(),
            **request.model_dump(exclude_none=True),
            SELECTOR: base.selector | request.selector,
            EXTRA: base.extra | request.extra,
        }
    )
