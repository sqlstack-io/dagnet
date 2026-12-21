# Share outputs between workers

Set `artifact_store` in `dagnet.toml` for each target. Workers on the same target need access to the same files or bucket. Give separate targets different locations.

```toml
[targets.dev]
artifact_store = "file://.dagnet/artifacts/"

[targets.shared]
artifact_store = "s3://example-data/orders/"
```

Relative paths start at the project file's directory. For S3, configure credentials on the workers and set a bucket lifecycle rule to abort incomplete multipart uploads after one day (`AbortIncompleteMultipartUpload`). Do not expire completed objects with that rule.

## Return a directory from an asset

Write files to scratch space and return `ArtifactDir.from_path()` before the task ends. A downstream asset can read one file with `open()`, download the directory with `download()`, or pass `uri` to a reader with access to the store.

```python
from dagnet import ArtifactDir, asset

@asset(cache=True, retention="90d")
def orders(ctx):
    output = ctx.scratch_dir("orders")
    (output / "count.txt").write_text("12")
    return ArtifactDir.from_path(output)

@asset(depends_on=orders, retention="transient")
def summary(ctx, orders: ArtifactDir):
    with orders.open("count.txt") as stream:
        return {"count": int(stream.read())}
```

Use `ArtifactFile.from_path()` for a single file. Return JSON values directly. Install the corresponding libraries on both workers to share Polars, pandas or PyArrow tables as Parquet. For pandas, also install PyArrow.

## Select assets to build

Save the example as `project.py` beside `dagnet.toml`. Preview the execution order without running any assets, then build `orders` and its downstream assets:

```sh
dgn plan orders+ --target dev
dgn build orders+ --target dev
```

Without a selector, both commands include every asset. Include all inputs when building. For example, `+summary` selects `summary` and its upstream assets.

| Selection | Effect |
| --- | --- |
| `orders` or `--select orders` (`-s orders`) | Combine named assets with other selections. |
| `tag:report` | Select assets tagged `report`. |
| `--select-file assets.txt` | Add one selector per line. Blank lines and lines starting with `#` are ignored. |
| `--exclude summary` | Remove `summary` after combining selections. |
| `--job nightly` | Read `select` and `[settings.params]` from `orchestration/jobs/nightly.toml`. Use `--no-job-settings` to keep only the selection. |

## Reuse an asset result

Run the first command twice. On the second run, `orders` returns the original directory URI without running the function. `summary` still runs because caching is off by default.

```sh
dgn build --target dev --json
dgn build --target dev --no-cache
```

Use `cache=True` only when the asset's output depends on its code, input contents, parameters and configuration. Changes to those inputs, the partition or the mapped item invalidate a match. DagNet skips archived, missing and expired results. `--no-cache` bypasses reuse for the whole run without replacing a cached result. Set `cache=False` to always run a particular asset.

Pass a JSON object with `--params '{"quantity": 3}'` and read it from `ctx.params`. Include a version for external data or imported helpers that affect the result. When calling `run_asset` directly, use `config_fingerprint` to identify those dependencies. Avoid caching assets with side effects or unversioned external inputs.

## Preview cleanup before deleting anything

Cleanup is off by default. To enable it, add this to `dagnet.toml`:

```toml
[janitor]
enabled = true
archive_days = 7
exclude_patterns = ["artifacts/inventory/*"]

[janitor.jobs.daily]
target = "dev"
```

```sh
dgn janitor --target dev --json
dgn janitor --target dev
```

The first command previews the actions as JSON. The second asks for confirmation in an interactive terminal. To schedule cleanup, have your scheduler run `dgn janitor --job daily --auto-approve`. Only use `--auto-approve` when you want to apply the actions without confirmation.

| Retention | What cleanup does |
| --- | --- |
| `keep` (default) | Keeps the output indefinitely. |
| `transient` | Deletes the output after one day. |
| `90d` | Archives the output after 90 days. Use another positive day count to change the duration. |

Cleanup preserves pinned outputs and the latest durable version for each asset, partition and mapped item. It removes incomplete uploads only when the local index identifies the writer and its upload lock has been released.

## Recover after losing the index

Run `dgn janitor --target dev --scan-store --json` to list the store, rebuild the index from manifests and preview cleanup. Check `incomplete_uploads` for reservations with no matching local owner. Each entry shows the run ID, prefix, age in seconds and uploaded payload bytes. Even `--auto-approve` leaves these files alone. Retry with a new run ID.

For manual cleanup, stop the writer and confirm that the reported prefix still has no `_manifest.json`. Delete only the payloads listed in that prefix's `_VERSION.json`, then delete `_VERSION.json` last. If a maintenance process stopped unexpectedly, confirm that no cleanup or pin operation is running before removing its `_CLEANING.json` marker. Leave the files alone if you cannot confirm ownership.

## Restore an archived version

Archived files stay in place but DagNet stops serving them. To restore a version before the archive period ends, remove its `_ARCHIVED.json` marker and rebuild the index with `dgn janitor --target dev --scan-store --json`. A later cleanup can archive an expired version again, so exclude it to retain it.
