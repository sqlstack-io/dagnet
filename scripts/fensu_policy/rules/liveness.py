"""Keep scheduler and task process liveness independent of the control writer."""

from __future__ import annotations

from fensu import AnalyzerId, Family, Fault, Project, RuleContext, rule

from scripts.fensu_policy._helpers.writer import writer_access_lines
from scripts.fensu_policy.constants import LIVENESS_PATHS


@rule(
    code="XSB084",
    family=Family.CUSTOM,
    slug="control-writer-free-liveness",
    message="liveness paths must not access the control writer",
    remediation="Use Liveness for the fixed probe, renewal and heartbeat operations.",
    cacheable=False,
    analyzers=(AnalyzerId.RUST,),
    options=(LIVENESS_PATHS,),
)
def control_writer_free_liveness(*, project: Project, ctx: RuleContext) -> list[Fault]:
    del project
    guarded: set[str] = {
        entry.partition("=")[0] for entry in ctx.option(LIVENESS_PATHS)
    }
    faults: list[Fault] = []
    for facts in ctx.rust.files:
        path: str = facts.file.path.value
        if path not in guarded:
            continue
        guarded.remove(path)
        faults.extend(
            ctx.fault_for(path=ctx.repo_root / path, line=line, column=0)
            for line in writer_access_lines(source=facts.source)
        )
    faults.extend(
        ctx.fault_for(
            path=ctx.repo_root / "fensu.toml",
            line=1,
            column=0,
            message=f"liveness path {path} matches no Rust file; check the boundary",
        )
        for path in sorted(guarded)
    )
    return faults
