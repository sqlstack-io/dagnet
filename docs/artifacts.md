# Share outputs between run processes

Set `artifact_store` for each target in `dagnet_project.toml`. Run processes on the same target need access to the same directory or bucket. Give separate targets different locations.

```toml
default_target = "dev"

[targets.dev]
artifact_store = "file://.dagnet/artifacts/"
```

Relative paths start at the project file's directory. For run processes on different machines, use a shared directory or an `s3://` URI. Configure S3 credentials on the run processes and set a bucket lifecycle rule to abort incomplete multipart uploads after one day. Do not expire completed objects with that rule.

## Return a directory from an asset

Save this example in `python/nodes/orders.py`. The `orders` asset writes to scratch space and returns the directory before the asset finishes. The `summary` asset reads the saved directory from `ctx.result_of(orders).payload`.

```python
from dagnet.artifacts import ArtifactDir
from dagnet.assets import asset

@asset(cache=True, retention="90d")
def orders(ctx):
    output = ctx.scratch_dir("orders")
    (output / "count.txt").write_text(str(ctx.vars.get("quantity", 12)))
    return ArtifactDir.from_path(output)

@asset(depends_on=orders, cache=False, retention="transient")
def summary(ctx):
    directory = ctx.result_of(orders).payload
    with directory.open("count.txt") as stream:
        return {"count": int(stream.read())}
```

Use `directory.download()` for the full directory or `directory.uri` for a reader with access to the store. For a single file, import `ArtifactFile` from `dagnet.artifacts` and return `ArtifactFile.from_path()` with the file path. Return JSON values directly. Install the corresponding libraries on both run processes to share Polars, pandas or PyArrow tables as Parquet. For pandas, also install PyArrow.

## Reuse an asset result

Run these commands from the directory containing `dagnet_project.toml`. On the second build, `assets.orders.cached` is `true` and the URI stays the same. `summary` runs every time because it sets `cache=False`.

```sh
dgn build --json
dgn build --json
dgn build --vars quantity=3 --json
dgn build --no-cache --json
```

The third build changes `quantity` in `ctx.vars`, so `orders` writes a new directory. The fourth bypasses reuse for the whole run. DagNet skips archived, missing and expired results.

Use `cache=True` only when the same inputs give the same output and skipping the work has no side effects. DagNet compares input content, variables, project configuration, Python implementation and version, DagNet version and the contents of `uv.lock`. Keep installed packages in sync with the lockfile. Even `--no-cache` requires a [locked project](projects.md#choose-a-target-and-supply-values).

DagNet checks the asset and its project imports, including the code and resolved settings of providers injected by parameter name. Comments, docstrings and formatting don't count. If DagNet can't compare a provider setting, it runs the asset.

Leave caching off if the result depends on:

* Environment variables read directly, files outside declared inputs, live services or mutable provider state.
* The clock, time zone, Python hash seed, dynamic imports or inspecting docstrings.
* The order of keys in `ctx.vars` or metadata, upstream run IDs, timestamps or result history.

## Preview cleanup before deleting anything

Cleanup is off by default. To enable it, add this table to `dagnet_project.toml`:

```toml
[janitor]
enabled = true
```

Save the cleanup job in `orchestration/jobs/daily_job.toml`:

```toml
name = "daily_job"
description = "Clean up expired outputs."
targets = ["dev"]

[janitor]
retention_days = 2
archive_retention_days = 7
exclude_patterns = ["artifacts/inventory/*"]
```

```sh
dgn janitor --job daily_job --json
dgn janitor --job daily_job
```

The first command previews the actions as JSON. The second asks for confirmation in an interactive terminal if there are actions to apply. Use `--auto-approve` only when you want to apply the actions without confirmation.

| Retention | What cleanup does |
| --- | --- |
| `keep` (default) | Keeps the output indefinitely. |
| `transient` | Deletes the output once it is a day old. |
| `90d` | Archives the output once it is 90 days old and has reached the job's minimum age (`retention_days`). Use another positive day count to change the duration. |

The job keeps archived outputs for seven more days (`archive_retention_days`) and excludes matching inventory paths. Each output lives under `snapshot=<name>/` in the store, such as `snapshot=default/artifacts/inventory/v=<run ID>/`. A pattern matches either the whole path or the part after the snapshot, so `snapshot=my_branch/*` excludes one snapshot's outputs. Cleanup preserves pinned outputs and the latest durable version of each asset in each snapshot. It removes incomplete uploads only when the local index identifies the writer and its upload lock has been released.

## Recover after losing the index

Run `dgn janitor --job daily_job --scan-store --json` to list the store, rebuild the index from manifests and preview cleanup. Check `incomplete_uploads` for reservations with no matching local owner. Each entry shows the run ID, prefix, age in seconds and uploaded payload bytes. Even `--auto-approve` leaves these files alone. Retry with a new run ID.

For manual cleanup, stop the writer and confirm that the reported prefix still has no `_manifest.json`. Delete only the payloads listed in that prefix's `_VERSION.json`, then delete `_VERSION.json` last. If a maintenance process stopped unexpectedly, confirm that no cleanup or pin operation is running before removing its `_CLEANING.json` marker. Leave the files alone if you cannot confirm ownership.

## Restore an archived version

Archived files stay in place but DagNet stops serving them. To restore a version before the archive period ends, remove its `_ARCHIVED.json` marker and rebuild the index with `dgn janitor --job daily_job --scan-store --json`. A later cleanup can archive an expired version again, so exclude it to retain it.
