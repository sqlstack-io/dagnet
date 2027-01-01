"""Exercise the same declarations through the two installed hosts."""

import os
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread


def check_control(program, product, directory, root):
    location = "00000000-0000-4000-8000-000000000002"
    run = "00000000-0000-4000-8000-000000000001"
    runs = f"/api/control/locations/{location}/targets/dev/runs"
    cases = [(["runs"], runs), (["logs", run], f"{runs}/{run}/output/lines"),
             (["login", "--no-browser", "--target", "qa"], "/api/auth/cli/start")]
    variable = f"{product.upper()}_CONTROL_SERVER"
    requests = []

    class Endpoint(BaseHTTPRequestHandler):
        def do_GET(self):
            requests.append((self.server.server_port, self.path.partition("?")[0]))
            self.send_response_only(403)
            self.end_headers()

        do_POST = do_GET

    def invoke(args, **env):
        result = subprocess.run([program, *args], cwd=directory, capture_output=True, text=True,
                                env={"HOME": str(directory), "PATH": os.environ["PATH"], **env}, timeout=10)
        assert result.returncode != 0, result
        return result.stdout + result.stderr

    for args, _ in cases:
        message = invoke(args)
        assert variable in message and "--server" in message and "[control]" in message, message
    with HTTPServer(("127.0.0.1", 0), Endpoint) as project, HTTPServer(("127.0.0.1", 0), Endpoint) as override:
        for server in (project, override):
            Thread(target=server.serve_forever, daemon=True).start()
        try:
            (directory / f"{product}_project.toml").write_text(
                root + '[targets.qa.control]\nallow_http_login=true\n[control]\n'
                f'server="http://127.0.0.1:{project.server_port}"\nlocation="{location}"\n')
            assert "allow_http_login" in invoke(["login", "--no-browser"]) and not requests
            for server in (project, override):
                env = {} if server is project else {variable: f"http://127.0.0.1:{server.server_port}"}
                for args, path in cases:
                    message = invoke(args, **env)
                    assert requests == [(server.server_port, path)], (args, requests, message)
                    requests.clear()
        finally:
            project.shutdown()
            override.shutdown()


def check(program):
    standalone = program == "dgn"
    product = "dagnet" if standalone else "sqlbuild"
    root = 'name = "orders_demo"\ndefault_target = "dev"\n'
    root += ('[targets.dev]\nartifact_store = "file://outputs"\n' if standalone else
             'adapter = "duckdb"\n[connection]\ndatabase = "demo.duckdb"\n[targets.dev]\n')
    job = 'name = "orders_job"\ndescription = "Orders"\nselect = "orders"\ntargets = ["dev"]\n'
    group = 'name = "orders_job_group"\ndescription = "Orders"\njobs = ["orders_job"]\ntargets = ["dev"]\n'
    with TemporaryDirectory() as tmp:
        directory = Path(tmp)
        check_control(program, product, directory, root)
        if standalone:
            (directory / "pyproject.toml").touch()
            (directory / "uv.lock").write_text("version = 1\n")
        node = directory / "python/nodes/tasks/orders/asset.py"
        jobs = directory / "orchestration/jobs/orders_job.toml"
        groups = directory / "orchestration/job_groups/orders_job_group.toml"
        for path in (node, jobs, groups):
            path.parent.mkdir(parents=True)
        module = f"{product}.assets"
        asset = f'from {module} import asset\n\n@asset()\ndef orders(ctx):\n    """Return orders."""\n    return 1\n'
        node.write_text(asset)
        for project, local, extra, members, code, key in CASES:
            prefix, _, target = project.partition("targets.dev.")
            base = root.replace('default_target = "dev"', '') if project.startswith('default_target') else root
            (directory / f"{product}_project.toml").write_text(prefix + "\n" + base + target)
            (directory / f"{product}_local.toml").write_text(local)
            jobs.write_text(job + (extra.replace("settings.no_cache=", "settings.reuse=") if standalone else extra))
            groups.write_text(group.replace('"orders_job"', '"absent"') if members == 'absent' else group + members)
            override = ["--target", "dev"] if key == "default_target" else []
            for command in ("plan", "build"):
                result = subprocess.run([program, command, "--select", "job:orders_job", *override], cwd=directory,
                                        env={**os.environ, "NO_COLOR": "1"}, capture_output=True, text=True, timeout=30)
                output = result.stdout + result.stderr
                valid = result.returncode == 0 if not code else (
                    result.returncode != 0 and f"[{code}]" in output and key in output
                )
                if members == 'absent':
                    assert 'orders_job_group.toml:3:9:' in output, output
                if standalone and key == "nope":
                    assert output.count("settings") == 1, output
                assert valid, (program, command, project, local, extra, members, code, key, output)
        (directory / f"{product}_project.toml").write_text(root)
        (directory / f"{product}_local.toml").write_text("")
        groups.write_text(group)
        jobs.write_text(job + "[retry]\nattempts=3\n")
        attempts = directory / "attempts"
        def verify_attempts(enabled, disabled):
            for flags, expected in (([], enabled), (["--no-job-settings"], disabled)):
                attempts.unlink(missing_ok=True)
                result = subprocess.run([program, "build", "--select", "job:orders_job", *flags], cwd=directory,
                                        capture_output=True, text=True, timeout=30)
                assert (result.returncode == 0) == (expected == "xx") and attempts.read_text() == expected, (program, flags, expected, result)

        if not standalone:
            model = directory / "sql/models/items.sql"
            hook = directory / "sql/hooks/python/items_hook.py"
            for path in (model, hook):
                path.parent.mkdir(parents=True)
            jobs.write_text(jobs.read_text().replace('select = "orders"', 'select = "items"'))
            model.write_text('MODEL (description "Count items.", materialized table, pre_hooks [python("items_ready")]);\nSELECT 1 AS item_id\n')
            hook.write_text(f'''from pathlib import Path
from sqlbuild.hooks import hook

@hook
def items_ready():
    """Wait for items."""
    marker = Path({str(attempts)!r})
    with marker.open("a") as stream:
        stream.write("x")
    if marker.read_text() == "x":
        raise ValueError("items not ready")
''')
            verify_attempts("xx", "x")
            jobs.write_text(job + "[retry]\nattempts=3\n")
        source = f'''from pathlib import Path
from {module} import asset
from {product}.retries import RetryPolicy

@asset(POLICY)
def orders(ctx):
    """Count orders after a transient failure."""
    marker = Path({str(attempts)!r})
    with marker.open("a") as stream:
        stream.write("x")
    if marker.read_text() == "x":
        raise ValueError("orders not ready")
    return 1
'''
        for policy, enabled, disabled in (
            ("retry=RetryPolicy(max_attempts=2, initial_delay_seconds=0, retry_on=ValueError)", "xx", "xx"),
            ("retry=RetryPolicy(max_attempts=1)", "x", "x"),
            ("", "xx", "x"),
        ):
            node.write_text(source.replace("POLICY", policy))
            verify_attempts(enabled, disabled)
        attempts.unlink()
        other = jobs.with_name("second_job.toml")
        other.write_text(job.replace("orders_job", "second_job") + "[retry]\nattempts=2\n")
        for policy in ("", "retry=RetryPolicy(max_attempts=1)"):
            node.write_text(source.replace("POLICY", policy))
            result = subprocess.run([program, "plan", "--select", "job:orders_job", "job:second_job"], cwd=directory,
                                    capture_output=True, text=True, timeout=30)
            assert (result.returncode == 0) == bool(policy), result
            if not policy:
                assert all(name in result.stderr + result.stdout for name in ("orders_job", "second_job", "retr")), result
        other.unlink()
        node.write_text(asset)
        checks = node.with_name("checks.py")
        for failure, enabled in (("raise ValueError('not ready')", "xx"), ("return ctx.fail(message='invalid orders')", "x")):
            checks.write_text(f'''from pathlib import Path
from python.nodes.tasks.orders.asset import orders
from {product}.checks import check

@check(depends_on=orders, severity="error")
def valid_orders(ctx):
    """Validate orders."""
    marker = Path({str(attempts)!r})
    with marker.open("a") as stream:
        stream.write("x")
    if marker.read_text() == "x":
        {failure}
    return ctx.pass_()
''')
            verify_attempts(enabled, "x")
        if standalone:
            jobs.write_text(job + 'exclude="check:valid_orders"\n')
            for selector in ("job:orders_job", "orders_job", "orders_job_group"):
                attempts.unlink(missing_ok=True)
                result = subprocess.run([program, "build", "--select", selector], cwd=directory, capture_output=True, text=True, timeout=30)
                assert result.returncode == 0 and not attempts.exists(), result
            result = subprocess.run([program, "build", "--select", "orders_job", "check:valid_orders"], cwd=directory, capture_output=True, text=True, timeout=30)
            assert result.returncode != 0 and attempts.read_text() == "x", result
    print(f"{program}: {len(CASES)} project cases passed for plan and build", flush=True)


# Project prefix, local file, job suffix, group suffix, expected diagnostic and field.
CASES = [
    ("", "", "", "", "", ""),
    ("default_target=7", "", "", "", "D001", "default_target"),
    ('default_target=""', "", "", "", "D001", "default_target"),
    ("", 'target=""', "", "", "D001", "target"),
    ("", 'target="  "', "", "", "D001", "target"),
    ("", "target=false", "", "", "D001", "target"),
    ("", "target=7", "", "", "D001", "target"),
    ("targets.dev.env_file=7", "", "", "", "D001", "env_file"),
    ("", "", "", "absent", "D017", "absent"),
    ("nope.x=1", "", "", "", "D001", "nope"),
    ("", "nope.x=1", "", "", "D001", "nope"),
    ("settings.not_a_setting=1", "", "", "", "D001", "not_a_setting"),
    ("settings.concurrency=0", "", "", "", "D001", "concurrency"),
    ('settings.cancel_grace="bad"', "", "", "", "D001", "cancel_grace"),
    ("pools.api=1", "", "", "", "D001", "pools"),
    ("targets.dev.pools.api=1", "", "", "", "D001", "pools"),
    ("", "", "pools.api=1", "", "D017", "pools"),
    ("", "", "", "pools.api=1", "D017", "pools"),
    ('job_concurrency_limits.api="bad"', "", "", "", "D001", "api"),
    ("job_concurrency_limits.api=10001", "", "", "", "D001", "api"),
    ("targets.dev.job_concurrency_limits.zzz=5", "", "", "", "D001", "zzz"),
    ('targets.dev.control.server="https://example.com"', "", "", "", "D001", "server"),
    ("targets.dev.vars.day=2026-01-01", "", "", "", "D001", "day"),
    ("", "", "bad=1", "", "D017", "bad"),
    ("", "", "", "bad=1", "D017", "bad"),
    ("", "", "job_concurrency_limits.api=1", "", "D017", "api"),
    ("", "", "", "job_concurrency_limits.api=1", "D017", "api"),
    ("job_concurrency_limits.api=2\ntargets.dev.job_concurrency_limits.api=1", "", "job_concurrency_limits.api=2", "", "D017", "api"),
    ("", "", "retry.attempts=1", "", "D017", "attempts"),
    ("", "", "", "retry.attempts=2", "", ""),
    ("", "", "", "retry.attempts=1", "D017", "attempts"),
    ("", "", "resources.cpus=2", "", "D017", "resources"),
    ("", "", "container_limits.cpus=2\nresources.cpus=1", "", "D017", "resources"),
    ("", "", "container_limits.cpus=0", "", "D017", "cpus"),
    ("", "", 'container_limits.cpus=2\ncontainer_limits.memory="3g"', "", "", ""),
    ("", "", 'settings.resources="cpu=2"', "", "D017", "resources"),
    ("", "", 'schedule.cron="bad"', "", "D017", "timezone"),
    ("", "", "settings.concurrency=0", "", "D017", "concurrency"),
    ("", "", "", 'dependencies.wait_for="bad"', "D017", "wait_for"),
    ("job_concurrency_limits.api=1", 'target="dev"', "job_concurrency_limits.api=1\nsettings.no_cache=true\nsettings.fail_fast=true", "pin_version=true", "", ""),
]

if __name__ == "__main__":
    for host in sys.argv[1:] or ("dgn", "sqb"):
        check(host)
