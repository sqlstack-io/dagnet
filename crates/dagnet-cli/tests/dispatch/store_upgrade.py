"""Open populated release stores twice with the installed candidates on CI's PostgreSQL service."""

import os
import subprocess
from urllib.parse import urlsplit
from uuid import uuid4

import psycopg
from psycopg import sql


def history(db, prefix):
    events = "dgn_lifecycle_event_log" if prefix == "dgn" else "recall_events"
    return (
        db.execute(f"SELECT * FROM {events} WHERE event_type = 'run_worker_lost'").fetchall(),
        db.execute(f"SELECT run_id, status, worker_instance, claimed_at FROM {prefix}_runs ORDER BY run_id").fetchall(),
        db.execute(f"SELECT * FROM {prefix}_write_claims").fetchall(),
    )


def check(db, prefix, release, env, versions):
    subprocess.run(
        ["uvx", "--python", "3.12", "--from", release, prefix, "admin", "create-location", "orders"],
        env=env, check=True,
    )
    components = f"SELECT component, version FROM {prefix}_schema_components"
    assert dict(db.execute(components)) == versions
    db.execute(f"""
        INSERT INTO {prefix}_snapshots(snapshot_id, location_id, target, generation, git_dirty,
            environment_hash, {prefix}_version, manifest_digest, published_at)
        SELECT gen_random_uuid(), location_id, 'local', 1, false, 'env', '1', 'digest', now()
        FROM {prefix}_locations;
        INSERT INTO {prefix}_runs(run_id, location_id, target, snapshot_id, kind, origin, root_run_id,
            requested_by, selection_json, request_json, write_set_digest, status, queued_at,
            node_counts_json, last_event_storage_id, worker_instance, claimed_at)
        SELECT id, location_id, target, snapshot_id, 'job', 'manual', id, 'admin', '[]', '{{}}',
            'orders', state, now(), '{{}}', 1, gen_random_uuid(), now()
        FROM {prefix}_snapshots CROSS JOIN (VALUES (gen_random_uuid(), 'failed'),
            (gen_random_uuid(), 'running')) AS runs(id, state);
        INSERT INTO {prefix}_write_claims(target, node_key, run_id)
        SELECT target, 'asset:orders', run_id FROM {prefix}_runs WHERE status = 'running';
    """)
    if prefix == "dgn":
        db.execute("""INSERT INTO dgn_lifecycle_event_log(event_id, schema_version, event_type,
            occurred_at, run_id, payload_json, content_digest)
            SELECT gen_random_uuid(), 1, 'run_worker_lost', now(), run_id, '{"reason_code":"worker_lost"}', 'digest'
            FROM dgn_runs WHERE status = 'failed'""")
    else:
        db.execute("""INSERT INTO recall_events(event_id, occurred_at, event_type, event_kind, severity,
            producer, event_schema_version, run_id, payload, invocation_id, invocation_started_at,
            schema_version, producer_version, ingested_at, content_hash)
            SELECT gen_random_uuid(), now(), 'run_worker_lost', 'scheduler', 'error', 'scheduler', 1,
                run_id, '{"reason_code":"worker_lost"}', 'scheduler/' || run_id, now(), 1, '1', now(), 'digest'
            FROM sqb_runs WHERE status = 'failed'""")
    before = history(db, prefix)
    assert list(map(len, before)) == [1, 2, 1]
    expected = {**versions, "core": 43}
    if prefix == "sqb":
        expected["sqlbuild"] = 37
    else:
        expected["results"] = 35
        expected["publications"] = 38
    for name in ("customers", "products"):
        subprocess.run([prefix, "admin", "create-location", name], env=env, check=True)
        actual = dict(db.execute(components))
        assert actual == expected, (prefix, actual)
        assert history(db, prefix) == before, f"{prefix} changed loss events or claims on {name} open"
        assert db.execute(f"SELECT count(*) FROM {prefix}_node_resource_leases").fetchone() == (0,)
        assert db.execute(f"SELECT count(sandbox_worker_session_id) FROM {prefix}_runs").fetchone() == (0,)
    print(f"PASS {release} core {versions['core']} to 43 and reopen")


if __name__ == "__main__":
    url = os.environ["SQB_TEST_CONTROL_POSTGRES_URL"]
    with psycopg.connect(url, autocommit=True) as admin:
        # SQLBuild shipped core 40 and then 42, skipping 41.
        for prefix, release, key, versions in (
            ("dgn", "dagnet==0.36.0", "DAGNET_CONTROL_DATABASE_URL", {"core": 41, "events": 36, "publications": 37}),
            ("sqb", "sqlbuild-cli==0.417.6", "SQLBUILD_CONTROL_DATABASE_URL", {"core": 40, "sqlbuild": 36}),
        ):
            name = f"upgrade_{uuid4().hex}"
            target = urlsplit(url)._replace(path="/" + name).geturl()
            admin.execute(sql.SQL("CREATE DATABASE {}").format(sql.Identifier(name)))
            try:
                with psycopg.connect(target, autocommit=True) as connection:
                    check(connection, prefix, release, {**os.environ, key: target}, versions)
            finally:
                admin.execute(sql.SQL("DROP DATABASE {}").format(sql.Identifier(name)))
