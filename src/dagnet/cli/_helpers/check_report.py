"""Emit isolated check results to the configured file and terminal."""

import json
import sys
from pathlib import Path
from types import SimpleNamespace
from dagnet.engine.constants import CHECK_FAILURE


def report_checks(
    *, args: SimpleNamespace, checks: dict[str, dict[str, object]]
) -> int:
    path: Path = (
        Path(args.json_output)
        if args.json_output
        else args.project.parent / "target/run/checks/python_checks.json"
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(checks, indent=2) + "\n", encoding="utf-8")
    if args.json:
        print(json.dumps(checks))
    else:
        for name, result in checks.items():
            print(
                f"{name} {str(result['status']).upper()} {result['message'] or ''}".rstrip()
            )
    failed: bool = any(result["status"] == CHECK_FAILURE for result in checks.values())
    print("Checks failed." if failed else "Checks complete.", file=sys.stderr)
    return int(failed)
