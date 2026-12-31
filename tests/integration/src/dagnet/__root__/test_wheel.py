"""Exercise the installed package outside the source tree."""

import json
import logging
import pickle
import sys
from datetime import UTC, datetime
from importlib import import_module
from importlib.metadata import distribution, version
from importlib.util import find_spec
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest import TestCase

import dagnet
from dagnet import _native
from dagnet.orchestration_declarations.models.authoring import Calendar
from dagnet.provider.classes.provider import Provider
from dagnet.provider.classes.session import ProviderSession
from dagnet.runtime.output_capture.constants import COMMAND_OUTPUT_PRODUCER_VERSION

assert find_spec("sqlbuild") is None
assert find_spec("sqlbuild_cli") is None
source: Path = Path(__file__).resolve().parents[5] / "src" / "dagnet"
installed: Path = Path(dagnet.__file__).resolve().parent
assert source != installed and source.parent not in map(Path, sys.path)
assert installed == distribution("dagnet").locate_file("dagnet").resolve()
assert not any(path.suffix == ".pth" for path in distribution("dagnet").files)
files: set[Path] = {path.relative_to(source) for path in source.rglob("*.py")}
assert files and files == {path.relative_to(installed) for path in installed.rglob("*.py")}
for path in sorted(files):
    name = ".".join(("dagnet", *path.with_suffix("").parts)).removesuffix(".__init__")
    assert Path(import_module(name).__file__).resolve() == installed / path
print(f"Imported {len(files)} installed sources")

expected, written = _native.asset_version_hashes(
    [("orders", [], "la"), ("summary", ["orders"], "lb")],
    ["summary"],
    {"orders": "base_a"},
)
assert expected["summary"] == "b1d269f24b600f5b30f9b68dc34f0305ebf3c23b3657ebb147b6cae7ffaf8282"
assert written["summary"] == "1780fb66cc0e91d38e4be3c63ffa49e52abaa5365a68aad535ff04218f58ecc9"

from dagnet.diagnostics.classes.diagnostic_record_redactor import (
    DiagnosticRecordRedactor,
)
from dagnet.diagnostics.models import DiagnosticRoutingOptions
from dagnet.provider.exceptions import ProviderSetupError
from dagnet.provider.main.session import (
    DiscoveredProvider,
    build_provider_session,
    provider_session_scope,
)
from dagnet.python_nodes.exceptions import PythonNodeDiscoveryError
from dagnet.python_nodes.main.apply_asset import apply_asset
from dagnet.python_nodes.main.apply_check import apply_check
from dagnet.python_nodes.main.discovered_result_json import discovered_result_json
from dagnet.python_nodes.main.read_asset_definition import read_asset_definition
from dagnet.python_nodes.main.read_check_definition import read_check_definition
from dagnet.python_nodes.models import AssetDefinition, Discovered, Item, RetryPolicy
from dagnet.runtime.compute_logs.exceptions import InvalidCaptureIdError
from dagnet.runtime.compute_logs.main.run_with_compute_log_capture import (
    run_with_compute_log_capture,
)
from dagnet.runtime.compute_logs.models import CaptureMetadata
from dagnet.runtime.compute_logs.types import ComputeLogStream
from dagnet.runtime.execution_limits.exceptions import ExecutionDurationLimitError
from dagnet.runtime.execution_limits.main.cancel_running_statements import (
    cancel_running_statements,
    request_termination,
)
from dagnet.runtime.execution_limits.main.execution_deadline_scope import (
    execution_deadline_scope,
)
from dagnet.runtime.execution_limits.main.tracked_statement_connection import (
    CommandTerminated,
    tracked_statement_connection,
)
from dagnet.runtime.observability.exceptions import ObservabilityValidationError
from dagnet.runtime.observability.main.create_lifecycle_event import (
    create_lifecycle_event,
)
from dagnet.runtime.observability.main.invocation_scope import invocation_scope
from dagnet.runtime.observability.main.lifecycle_event_from_json import (
    lifecycle_event_from_json,
)
from dagnet.runtime.observability.main.lifecycle_event_to_json import (
    lifecycle_event_to_json,
)
from dagnet.runtime.output_capture.main.configured_output_capture_scope import (
    configured_output_capture_scope,
)


class OrderStore(Provider):
    batch_size: int


assert OrderStore.name() == "order_store"
assert OrderStore(batch_size=17).batch_size == 17
assert COMMAND_OUTPUT_PRODUCER_VERSION == version("dagnet")
calendar: Calendar = Calendar(name="daily", description="Daily orders", horizon="1d")
assert calendar._declared_at[0] == __file__
for shared_class in (
    _native.LocalFilesystemComputeLogStorage,
    _native.OutputCaptureDispatcher,
    _native.OutputDeliveryWorker,
):
    assert shared_class.__module__ == _native.__name__ == "dagnet._native"
    assert pickle.loads(pickle.dumps(shared_class)) is shared_class
assert (_native.SQL_TEXT_FIELD, _native.SQL_PRIVATE_RECORD_FIELD) == (
    "dagnet_sql",
    "dagnet_private_sql_record",
)
sql_message, sql_fields = _native.sql_log_record(
    sql="select 1",
    action="query",
    intent="build",
    query_id="q-1",
    context=None,
    identity={"invocation_id": "inv-1"},
)
assert sorted(sql_fields) == [
    "dagnet_invocation_id",
    "dagnet_sql_action",
    "dagnet_sql_digest",
    "dagnet_sql_intent",
    "dagnet_sql_query_id",
], sql_fields
sql_log: logging.LogRecord = logging.LogRecord(
    "dagnet.sql", logging.DEBUG, "/orders/build.py", 1, sql_message, None, None
)
sql_log.__dict__.update(sql_fields, dagnet_sql="select 1")
retained_sql: dict[str, object] | None = _native.compute_diagnostic_log_fields(
    record=sql_log, invocation_id="inv-1", include_sql_text=True
)
assert retained_sql is not None
assert (retained_sql["producer"], retained_sql["logger"]) == ("dagnet", "dagnet.sql"), retained_sql
assert _native.chunk_command_output_text(text="a雪🙂x", max_bytes=4) == (
    "a雪",
    "🙂",
    "x",
)
policy: SimpleNamespace = SimpleNamespace(
    initial_delay_seconds=2, backoff_multiplier=3, max_delay_seconds=10, jitter=False
)
assert [_native.retry_delay_seconds(retry_policy=policy, retry_index=i) for i in range(3)] == [
    2,
    6,
    10,
]

case: TestCase = TestCase()
if sys.platform == "win32":
    from tempfile import TemporaryFile

    from dagnet.resources.classes.node_process import NodeProcess
    from dagnet.resources.exceptions import MemoryLimitExceeded

    with TemporaryFile() as output:
        node = NodeProcess(cpu=1, memory=128 << 20)
        start = "import sys, psutil; assert sys.stdin.read() == 'go'; assert len(psutil.Process().cpu_affinity()) == 1"
        assert node.run(command=["-c", start], request=b"go", output=output) == 0
        allocate = ["-c", start + "; import subprocess; subprocess.run([sys.executable, '-c', 'data = bytearray(160 << 20); print(len(data), flush=True)'], check=True)"]
        assert NodeProcess(cpu=1, memory=256 << 20).run(command=allocate, request=b"go", output=output) == 0
        output.seek(0)
        assert int(output.read()) == 160 << 20
        output.seek(0)
        output.truncate()
        with case.assertRaises(MemoryLimitExceeded) as failure:
            node.run(command=allocate, request=b"go", output=output)
        output.seek(0)
        assert output.read() == b""
        print(f"Windows job peak: {failure.exception.used_bytes} bytes, limit: {failure.exception.leased_bytes} bytes")
        assert failure.exception.leased_bytes == 128 << 20
        assert failure.exception.used_bytes > 0 and failure.exception.used_bytes % 4096 == 0

with case.assertRaises(ValueError):
    RetryPolicy(retry_on=[KeyError, 42])
with case.assertRaises(PythonNodeDiscoveryError):
    apply_asset(cancel_grace="0s")


def test_given_decorators_when_discovered_then_metadata_matches() -> None:
    @apply_asset(
        retry=RetryPolicy(retry_on=KeyError),
        cancel_grace="0mo1m2s",
        columns=[{"name": "id"}],
    )
    def orders(count: int) -> int:
        return count

    @apply_check(depends_on=orders)
    def balanced() -> bool:
        return True

    asset: AssetDefinition | None = read_asset_definition(orders)
    assert asset.cancel_grace_seconds == 62 and asset.columns[0].name == "id"
    assert asset.retry.retry_on == (KeyError,) and read_check_definition(balanced).depends_on == (
        orders,
    )
    items: Discovered = Discovered(items=(Item(id="west", args={"count": 8}),))
    result: str = discovered_result_json(
        returned=items, functions=(orders,), provider_names=frozenset()
    )
    assert json.loads(result)["items"][0]["args"] == {"count": 8}
    with case.assertRaises(PythonNodeDiscoveryError):
        discovered_result_json(returned=[], functions=(orders,), provider_names=frozenset())


test_given_decorators_when_discovered_then_metadata_matches()

calls: list[object] = []


class Inventory(Provider):
    def setup(self, ctx: object) -> None:
        calls.append(ctx)

    def teardown(self) -> None:
        calls.append("closed")


providers: tuple[DiscoveredProvider, ...] = (DiscoveredProvider("inventory", Inventory),)
with build_provider_session(discovered_providers=providers, setup_context="opened") as session:
    with provider_session_scope(session):
        with build_provider_session(discovered_providers=providers) as nested:
            assert nested is session and not calls
            inventory = nested.get("inventory")
        assert session.get("inventory") is inventory
    assert session.get("inventory") is inventory and calls == ["opened"]
assert calls == ["opened", "closed"]
owner: ProviderSession = build_provider_session(
    discovered_providers=providers, setup_context="manual"
)
with provider_session_scope(owner):
    with build_provider_session(discovered_providers=providers) as nested:
        inventory = nested.get("inventory")
assert owner.get("inventory") is inventory and calls[-1] == "manual"
owner.close()
assert calls[-1] == "closed"
with build_provider_session(
    discovered_providers=(DiscoveredProvider("orders", OrderStore),)
) as session:
    with case.assertRaises(ProviderSetupError):
        session.get("orders")

records, failures = [], []
with invocation_scope("orders") as identity:
    event = create_lifecycle_event(event_type="invocation_started", payload={"command": "build"})
    assert event.producer == "dagnet" and event.producer_version == version("dagnet")
    assert lifecycle_event_from_json(lifecycle_event_to_json(event)) == event
    with case.assertRaises(ObservabilityValidationError):
        event.with_invocation_sequence(-1)
    with configured_output_capture_scope(
        exporter_scope=SimpleNamespace(export_output=records.extend),
        identity=identity,
        failure_callback=failures.append,
    ):
        print("orders ready")
    assert not failures and len(records) == 1, (failures, records)
    assert "orders ready" in records[0].message
    assert (
        _native.command_output_from_json(_native.command_output_to_json(records[0])) == records[0]
    )
    with case.assertRaises(ValueError):
        _native.invocation_context_from_environment(
            environment={"DAGNET_INVOCATION_CONTEXT": "[1]"}
        )

assert "sample-value" not in str(
    DiagnosticRecordRedactor.value(name="password", value="sample-value")
)


def test_given_log_storage_when_captured_then_records_are_redacted() -> None:
    def operation() -> int:
        print("captured")
        logging.getLogger("dagnet.orders").info("opened password=sample-value")
        return 7

    with TemporaryDirectory() as directory:
        now: datetime = datetime.now(UTC)
        metadata: CaptureMetadata = CaptureMetadata(
            1, "orders", "build", directory, now, now.date().isoformat()
        )
        storage: _native.LocalFilesystemComputeLogStorage = (
            _native.LocalFilesystemComputeLogStorage(project_dir=directory)
        )
        storage.start_capture(metadata)
        assert (
            run_with_compute_log_capture(
                storage=storage,
                metadata=metadata,
                failure_callback=lambda error, channel: failures.append((error, channel)),
                routing_options=DiagnosticRoutingOptions(),
                operation=operation,
            )
            == 7
        )
        assert not failures, failures
        with _native.LocalFilesystemComputeLogStorage(project_dir=directory) as reader:
            assert reader.is_complete(invocation_id="orders")
            assert reader.get_metadata(invocation_id="orders").exit_code == 7
            assert (
                reader.read(invocation_id="orders", stream=ComputeLogStream.STDOUT).data
                == b"captured\n"
            )
            diagnostic: dict[str, object] = json.loads(
                reader.read(invocation_id="orders", stream=ComputeLogStream.DIAGNOSTICS).data
            )
            assert diagnostic["producer"] == "dagnet" and "sample-value" not in str(diagnostic)
            with case.assertRaises(InvalidCaptureIdError):
                reader.get_metadata(invocation_id="../other")


test_given_log_storage_when_captured_then_records_are_redacted()

with case.assertRaises(ExecutionDurationLimitError):
    with execution_deadline_scope(
        max_duration_seconds=0,
        max_duration="0s",
        target_name="orders",
        remediation=None,
    ):
        pass
cancelled: list[object] = []
connection: object = object()
adapter: SimpleNamespace = SimpleNamespace(interrupt_connection=cancelled.append)
with tracked_statement_connection(adapter=adapter, connection=connection):
    cancel_running_statements()
assert cancelled == [connection]
request_termination()
with case.assertRaises(CommandTerminated):
    with tracked_statement_connection(adapter=adapter, connection=connection):
        raise AssertionError("admitted a statement after termination")
cyclic: list[object] = []
cyclic.append(cyclic)
with case.assertRaises(ObservabilityValidationError):
    _native.freeze_lifecycle_json(value=cyclic, path="payload")
with case.assertRaises(ValueError):
    _native.OutputCaptureDispatcher(
        exporter=SimpleNamespace(),
        invocation_id="orders",
        run_id=None,
        external_context={"items": cyclic},
    )
cyclic.append(cyclic)
assert DiagnosticRecordRedactor.value(name="items", value=cyclic) == ["[REDACTED]"] * 2
assert "sqlbuild" not in sys.modules
