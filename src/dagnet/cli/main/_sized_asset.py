"""Only version identities cross the process boundary. The child writes the output."""

import sys
from collections.abc import Callable
from pathlib import Path
from tempfile import TemporaryFile
from types import SimpleNamespace

from pydantic import TypeAdapter

from dagnet.artifacts.classes.blob_store import BlobStore
from dagnet.artifacts.exceptions import ArtifactError
from dagnet.artifacts.main.open_artifact_store import open_artifact_store
from dagnet.artifacts.models import ArtifactVersion
from dagnet.cli._helpers.discover_plan import discover_plan
from dagnet.cli._helpers.discovery import project_imports
from dagnet.cli._helpers.run_outcomes import run_process_report
from dagnet.cli.classes.run_process_output import RunProcessOutput
from dagnet.cli.main._project import configure_project
from dagnet.cli.models import NodePublication, NodeRequest
from dagnet.engine.classes.input_reads import InputReads
from dagnet.engine.classes.node_output import NodeOutput
from dagnet.engine.main.prepare_asset import prepare_asset
from dagnet.engine.models import PythonNodeSkipResult
from dagnet.provider.classes.session import ProviderSession
from dagnet.provider.main.session import build_provider_session, provider_session_scope
from dagnet.python_nodes.main.identity_pass import identity_pass
from dagnet.resources.classes.node_process import NodeProcess


def sized_asset(
    *, request: NodeRequest, process: NodeProcess
) -> NodePublication | PythonNodeSkipResult:
    with TemporaryFile() as output:
        code: int = process.run(
            command=[
                "-c",
                "import sys; data=sys.stdin.buffer.read(); sys.path.append(sys.argv[1]); "
                "from dagnet.cli.main._sized_asset import _execute_child; _execute_child(data)",
                str(Path(__file__).resolve().parents[3]),
            ],
            request=request.model_dump_json().encode(),
            output=output,
        )
        if code:
            raise ArtifactError(
                f"Asset {request.version.asset} exited with status {code}"
            )
        output.seek(0)
        result: NodePublication | PythonNodeSkipResult = TypeAdapter(
            NodePublication | PythonNodeSkipResult
        ).validate_json(output.read())
        if isinstance(result, NodePublication) and result.manifest.version != request.version:
            raise ArtifactError("Asset output does not match the requested version")
        return result


def _execute_child(data: bytes) -> None:
    request: NodeRequest = NodeRequest.model_validate_json(data)
    NodeProcess.check_gpu(request.gpu)
    version: ArtifactVersion = request.version
    key: str = f"asset:{version.asset}"
    args: SimpleNamespace = configure_project(
        SimpleNamespace(
            project_dir=request.project.parent,
            target=request.target,
            command="build",
            select=[key],
            exclude=[],
            no_audits=True,
            vars={},
            concurrency=1,
            claim={"selection": [key]},
        )
    )
    with (
        run_process_report() as report,
        RunProcessOutput.scope(args=args, run_id=request.run_id, supervised=True),
        NodeOutput.scope(key),
        project_imports(args.project.parent),
    ):
        plan, providers = discover_plan(args)
        store: BlobStore = open_artifact_store(
            project=args.project, target=args.target, config=args.config
        )
        session: ProviderSession = build_provider_session(
            discovered_providers=providers,
            setup_context=SimpleNamespace(target_config=args.target_config),
        )
        with session, provider_session_scope(session), identity_pass():
            store.upload_owner = request.owner
            reads: InputReads = InputReads()
            task: (
                ArtifactVersion | Callable[[], ArtifactVersion | PythonNodeSkipResult]
            ) = prepare_asset(
                function=plan.functions[version.asset],
                job_retry=request.job_retry,
                store=store,
                version=version,
                inputs=request.inputs,
                pinned=request.pinned,
                config=(request.vars, request.config_fingerprint),
                child=(request.resources, reads),
            )
            result: ArtifactVersion | PythonNodeSkipResult = (
                task if isinstance(task, ArtifactVersion) else task()
            )
        report.write(_publication(result=result, store=store, reads=reads))


def _publication(*, result: ArtifactVersion | PythonNodeSkipResult, store: BlobStore, reads: InputReads) -> str:
    if isinstance(result, PythonNodeSkipResult):
        return TypeAdapter(PythonNodeSkipResult).dump_json(result).decode()
    if store.pending_manifest is None:
        raise ArtifactError("Missing pending asset output")
    return NodePublication(
        manifest=store.pending_manifest, reusable=reads.reusable, requests=reads.requests
    ).model_dump_json()
