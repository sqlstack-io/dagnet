#!/usr/bin/env bash
set -euo pipefail

consumer=${1:?Set SQLBUILD_DIR to a SQLBuild checkout}
wheels=("$2"/dagnet-*.whl)
[[ ${#wheels[@]} == 1 && -f ${wheels[0]} ]] || { echo 'Expected one DagNet wheel' >&2; exit 1; }
wheel=$(realpath "${wheels[0]}")
cd "$consumer"
# The E2E fixtures launch .venv/bin/sqb directly. Match SQLBuild CI's Python
# distribution too: its SQLite supports LIKE on the binary recall payloads.
export UV_PROJECT_ENVIRONMENT="$PWD/.venv"
uv sync --locked --managed-python --inexact --extra dagster --extra rivers --extra bigquery
# Resolve the candidate with the development dependencies so it cannot silently break dbt.
uv pip install --python "$UV_PROJECT_ENVIRONMENT/bin/python" --group dev --reinstall-package dagnet "$wheel"
export PATH="$UV_PROJECT_ENVIRONMENT/bin:$PATH" UV_NO_SYNC=1
python - "$wheel" <<'PY'
from importlib.metadata import distribution
from pathlib import Path
import sqlite3
import shutil
import sys
import zipfile
import dagnet
from dagnet.provider.classes.provider import Provider
from sqlbuild.providers import Provider as HostProvider

installed = distribution('dagnet')
assert Path(shutil.which('sqb')).samefile('.venv/bin/sqb')
assert sqlite3.connect(':memory:').execute("SELECT CAST('exporter' AS BLOB) LIKE '%exporter'").fetchone() == (1,)
assert Path(dagnet.__file__).resolve() == installed.locate_file('dagnet/__init__.py').resolve()
assert HostProvider is Provider
with zipfile.ZipFile(sys.argv[1]) as wheel:
    for path in wheel.namelist():
        if path.startswith('dagnet/') and not path.endswith('/'):
            assert installed.locate_file(path).read_bytes() == wheel.read(path), path
PY
python -m pytest -n auto --dist loadfile -m 'not real_warehouse and not dbt and not performance' \
    tests/unit/src/sqlbuild/{diagnostics,provider,python_nodes} \
    tests/unit/src/sqlbuild/runtime/{compute_logs,execution_limits,observability,output_capture,user_code} \
    tests/integration/src/sqlbuild/cli/commands/main/test_startup_import_footprint.py \
    tests/integration/src/sqlbuild/runtime/compute_logs \
    tests/e2e/src/sqlbuild/integrations/{dagster,rivers} \
    tests/e2e/src/sqlbuild/cli/commands/main/providers \
    tests/e2e/src/sqlbuild/cli/commands/main/build/test_python_*.py
