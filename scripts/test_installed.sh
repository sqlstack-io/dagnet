#!/usr/bin/env bash
set -euo pipefail

dagnet=$(cd "$(dirname "$0")/.." && pwd)
wheels=$(realpath "${2:?Give the directory with all three wheels}")
cmp "$dagnet/.github/sqlbuild-rust-ref" "$dagnet/.github/sqlbuild-ui-ref"
cd "${1:?Give the built SQLBuild checkout}"
uv sync --locked --managed-python --extra postgres --no-install-package sqlbuild --no-install-package sqlbuild-cli
uv pip install --no-deps --reinstall "$wheels"/*.whl
export SQB="$PWD/.venv/bin/sqb" PATH="$PWD/.venv/bin:$PATH"
"$SQB" --version
time python -I "$dagnet/crates/dagnet-cli/tests/dispatch/project_rules.py"
time python -I "$dagnet/crates/dagnet-cli/tests/dispatch/store_upgrade.py"
time UV_NO_SYNC=1 python -m pytest -n auto --dist loadfile \
    tests/integration/src/sqlbuild/cli/commands/main/test_compile_prepared_artifacts.py \
    tests/integration/src/sqlbuild/compiler/compiled_project/publication/{test_control_outage,test_local_recovery}.py

cd ui
# group-run.spec.ts runs in layout. job-folders exercises both the group and its run on the server.
specs=(e2e/real/{job-folders,run-events,crash,retry-failure,retry-unstarted}.spec.ts)
for spec in "${specs[@]}"; do test -s "$spec"; done
time npx playwright test --project=real --workers=2 --trace=retain-on-failure "${specs[@]}"

# Only the browser harness is shared. The standalone server must not be able to import SQLBuild.
test ! -e e2e/real/dagnet-installed.spec.ts
trap 'rm -f e2e/real/dagnet-installed.spec.ts' EXIT
cp "$dagnet/scripts/dagnet-installed.spec.ts" e2e/real/
time uv run --isolated --no-project --python 3.12 --with "$wheels"/dagnet-*.whl python -I -c \
    'import runpy, sys; runpy.run_path(sys.argv[1])["main"]("browser")' \
    "$dagnet/crates/dagnet-cli/tests/dispatch/readiness.py"
