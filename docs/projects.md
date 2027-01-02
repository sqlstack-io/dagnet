# Build and publish a Python project

In an empty directory, create a project and build its sample `orders` asset:

```bash
uv tool install dagnet --python 3.12
dgn init
uv lock
dgn plan
dgn build
dgn dev
```

Open the URL printed by `dgn dev`. Press Ctrl+C to stop it. Replace the sample
in `python/nodes/orders.py` with your own asset.

To try the [orders example](../crates/dagnet-cli/tests/dispatch/orders) with a
check and a scheduled job, start at the root of a release checkout:

```bash
cd crates/dagnet-cli/tests/dispatch/orders
export ORDER_COUNT=17
dgn build --json
```

Look for `checks.counted.status` equal to `pass`. Set `ORDER_COUNT=16` and run
the build again to see the check fail. Restore `17` before running the job again.

## Choose a target and supply values

`dgn dev`, `dgn plan` and `dgn build` require `pyproject.toml` and `uv.lock`
beside `dagnet_project.toml`. `dgn init` creates `pyproject.toml` with the
installed DagNet version if the file is missing. In an existing project without
that file, run `uv init --bare` and declare your dependencies. Run `uv lock`
and commit both files.

Use `dgn plan --target local` to check a target before building. Without
`--target`, DagNet reads `target` in `dagnet_local.toml`, then `default_target`
in `dagnet_project.toml`. Keep the local file out of version control.

```toml
# dagnet_project.toml
default_target = "local"

[targets.local]
artifact_store = "file://.dagnet/orders"

[targets.local.vars]
region = "${ENV:ORDERS_REGION}"
```

Set `ORDERS_REGION` before building, or pass `--vars region=west`. Assets read
`ctx.vars["region"]`. Command-line values override job `[settings.vars]`, then
target vars, then project vars. Write `$${ENV:ORDERS_REGION}` for literal text.
An unset environment reference stops the command with `P001`.

For a typed provider setting, declare a field on the provider. For example,
`day: date` with `from datetime import date` reads `DAY=2026-01-01` from the
environment or the target's `env_file`. Keep dates in vars quoted as text.
Provider setup receives `ctx.target_config` without vars. In an asset, use
`ctx.log.info(f"Building {ctx.target} for {ctx.run_id}")` to identify the run.

DagNet checks the project and local files (`D001`) and all job and group files
(`D017`), including jobs outside the selection. Use the file and key in the
error to correct a misspelling before running again.

## Choose what runs together

The [provider](../crates/dagnet-cli/tests/dispatch/orders/python/providers/order_source/provider.py)
reads `ORDER_COUNT`. The [asset](../crates/dagnet-cli/tests/dispatch/orders/python/nodes/orders.py)
requests `order_source` by name and saves the count in its result. The
[check](../crates/dagnet-cli/tests/dispatch/orders/python/nodes/verify.py) depends
on that asset and reads its result with `ctx.result_of(orders)`.
`ctx.results_of(orders, limit=3)` returns the newest results first, but when a group retry pins the input, it starts with the pinned result and includes only older results after it.

Both use the `daily` tag. In `orchestration/jobs/orders_job.toml`, `select`
chooses the tagged nodes and `schedule` sets the frequency independently of the tag:

```toml
name = "orders_job"
description = "Verify the order count."
select = "tag:daily"
schedule = { cron = "* * * * *", timezone = "UTC" }
```

Use `0 6 * * *` for a daily run at 06:00 UTC. Publish `default` again to apply a
changed schedule. Set `ORDER_COUNT` in the sandbox too. The snapshot carries
the code, not the value from your shell.

Use `dgn plan orders_job` or `dgn plan job:orders_job` to preview the job.
Combine selections with spaces, for example `dgn plan orders_job check:counted`.
Each job applies its own `exclude` before the selections combine. Use
`--exclude` to remove nodes from the combined plan.

To retry a failed asset locally and on the server, add `[retry]` to the job
file. For example, `attempts = 3` and `delay_seconds = 5` allow two more calls
to the asset, five seconds apart. Set `@asset(retry=RetryPolicy(max_attempts=1))`
to opt out. An asset's own policy always wins, even with `--no-job-settings`,
which ignores job settings and job retry defaults. The job retries a check
that raises an exception. A check that returns `ctx.fail(...)` runs once.

A selection can leave out a node's upstream assets. `dgn build check:counted`
runs only the check, which reads the latest successful result of `orders`. If
`orders` has never succeeded, the check fails and says to build it first.

## Limit simultaneous jobs

Declare a shared limit in `dagnet_project.toml`. A target can override a
declared limit. For example, allow four concurrent requests by default and
only one on `local`:

```toml
[job_concurrency_limits]
orders_api = 4

[targets.local.job_concurrency_limits]
orders_api = 1
```

Put `[job_concurrency_limits]` with `orders_api = 1` in each job or group file that needs one
slot. Use whole numbers from 1 to 10,000. The amount must fit on every target
the job or group lists. The server queues a second request until a slot frees
up. Separate local builds do not share a queue. For parallel assets within
one build, use `dgn build --concurrency 2`.

## Plan an asset's resource request

Use `dgn plan orders` to see the capacity an asset needs. Run jobs that
request resources through the server. A direct `dgn build` refuses
resource requests before starting any step.

```python
from dagnet.assets import Resources, asset

@asset(resources=Resources(cpu=4, memory="16Gi"))
def orders(ctx):
    """Count orders."""
    return 17
```

Read the lease in `ctx.resources`. For this asset, `cpu` is 4 and `memory`
is 17,179,869,184 bytes. Unrequested amounts (`cpu`, `memory`, `gpu` and
`gpu_memory`) are zero. `extra` is a read-only mapping, empty when no custom
devices are leased. The worker sets `OMP_NUM_THREADS` and `POLARS_MAX_THREADS`
to the requested CPU count before importing the asset in its own process.

### Change a request for one run

Use `--resources` on `dgn plan` or `dgn build` to override a profile or
individual amounts. A selector after `@` narrows the override to assets
already in the plan. It never adds assets.

```sh
dgn plan orders --resources memory=24Gi --resources cpu=6@orders --json
```

To give the job a default, put this in its TOML file:

```toml
[settings]
resources = ["memory=20Gi@orders"]
```

DagNet starts with the asset request, applies job settings, then applies
flags in order. The last value for each field wins. `--no-job-settings`
skips the job defaults. The job's `[container_limits]` table limits a
container where supported. It does not change asset requests.

Only assets that already request resources can receive overrides. A single
`--resources gpu=1,memory=12Gi` skips CPU-only assets entirely. Use
`--resources gpu=1 --resources memory=12Gi` to give them the memory too.
Each flag must apply to at least one selected asset. Plan shows the original
and final requests and why each value applied or was skipped. In JSON, see
`resource_overrides`.

### Check worker capacity

When planning a published snapshot, DagNet checks that one host can run every selected node in a job. It checks
total capacity, so a busy worker still counts. If one host has a GPU and
another has a custom board, put the GPU and board nodes in separate
[member jobs of a group](#run-jobs-in-order). Plan explains the conflict
and Build refuses the combined job before it enters the queue.

Request `gpu=1` for an exclusive NVIDIA GPU. The worker sets `CUDA_VISIBLE_DEVICES`
to the leased UUIDs before importing the asset. The run log shows the devices
and reserved memory. This reserves GPU memory without enforcing a hard limit.

To share a request, define a profile in `dagnet_project.toml` and use
`@asset(resources="small_gpu")`. A profile supplies the entire request.
An unknown profile name stops compilation.

```toml
[resource_profiles.small_gpu]
cpu = 4
memory = "16Gi"
gpu = 1
gpu_memory = "8Gi"
selector = { "gpu.model" = ["T4", "L4"] }
extra = { fpga = 1 }
```

Use whole CPU counts and positive device amounts with at most six decimal places.
`gpu_memory` requires `gpu`. Memory sizes use binary units (`Ki`, `Mi`,
`Gi`). `selector` lists acceptable values for a requested device's attribute,
and `extra` requests devices by name. Each named attribute must match one of
the listed values exactly. A worker label supplies the attribute on each
device unless the device reports its own value. Use the model name shown
on the worker, including any prefix.

## Share an NVIDIA GPU

GPUs are exclusive by default. To share a GPU on Linux, start NVIDIA Multi-Process
Service (MPS) for the worker account. Set these options in `worker.toml` on
a remote host or in `server.toml` for a built-in worker:

```toml
[hardware.nvidia]
sharing = "mps"
max_shares_per_gpu = 2
```

DagNet checks which GPUs the CUDA driver can use through MPS. A GPU without
MPS still accepts whole-device requests. The default limit is two concurrent
shares per GPU, even when a third request would fit.

Use `Resources(gpu=0.5, gpu_memory="8Gi")` to request half a GPU and 8 GiB
of device memory. Compilation rejects a fractional GPU without `gpu_memory`.
Use a whole percentage from 1% to 99% and a whole number of MiB. Plan flags
requests that mix whole and fractional GPUs, such as `gpu=1.5`.
The worker sets the MPS active thread percentage and device memory limit
before importing the asset. Leave room for CUDA context memory in that limit.

## Limit how long a node waits for capacity

By default the scheduler has no time limit while a worker can fit the request
but is busy. The run shows the waiting node and the time it has waited.
To bound that wait, set a positive fixed duration on the server:

```toml
[server]
placement_timeout = "6h"
```

The limit starts when the node first waits for capacity, not when the run
enters the queue. Reaching it fails the node with `placement_timeout`.
If no live worker available to this target can fit the request, the node
fails without waiting for the limit.

## Report sandbox worker capacity

If you can run jobs on a target, open **Status** to see each worker's
capacity, free memory and enforcement. After 30 seconds without a check-in,
**Status** marks a remote host **Offline** and shows when it last checked in.
The host stays listed for 24 hours after its last check-in unless it reconnects
sooner. DagNet excludes offline hosts from placement. Seven days after expiry,
DagNet removes the session if no run claim or resource lease still refers to it.

Open the run log to see the node's lease. If its process tree exceeds the
memory limit, the worker stops that tree and reports `memory_limit_exceeded`
with the used and allowed bytes.

Windows uses job objects. Linux limits CPU affinity and uses delegated
cgroup v2 limits when available. Without a hard memory limit, the watchdog
checks the process tree about once a second. It can catch excess use only
after allocation, so leave memory headroom. Linux adopts detached descendants
and Windows keeps them in the job. On macOS, keep processes attached to the
node: the watchdog cannot guarantee cleanup of detached processes it never
observes. Admission checks alone reserve
capacity without enforcing a limit on the process.

Workers detect CPUs, memory and NVIDIA GPUs automatically. To add a
device, put a Python file in a folder outside the project. Only the worker
operator should be able to write there. Use a real directory and regular
files, without symbolic links. On Unix, use files and folders owned by the
worker or root, with no group or public write access. Probes and binders run with the
worker's privileges and use its Python environment.

```python
from dagnet.hardware import BoundEnvironment, LeaseBinder, ResourceProbe, ResourceUnit

class FpgaProbe(ResourceProbe):
    kind = "fpga"

    def probe(self):
        return [ResourceUnit(unit_id="board-1", kind=self.kind, attributes={"model": "small"})]

class FpgaBinder(LeaseBinder):
    kind = "fpga"

    def bind(self, lease):
        return BoundEnvironment(env={"BOARD": lease.unit_id})

    def cleanup(self, lease):
        pass  # This board needs no reset.
```

Put `[hardware]` in `server.toml` for a built-in worker or in the remote
worker's own configuration file. Keep it out of `dagnet_project.toml`.

```toml
[hardware]
paths = ["/opt/dagnet/hardware"]
labels = { zone = "east" }
```

Define one probe and one binder per custom kind. Imported classes do not count.
An import error or duplicate probe or binder stops startup. Give each unit
a distinct ID on the host. A missing NVIDIA driver means no GPUs.

The binder receives one read-only `ResourceLease` per device with `kind`,
`unit_id`, `amount_microunits`, `memory_bytes` and `attributes`. Conflicting
environment values or a missing binder fail the node before it starts. Make
`cleanup` safe after a partial bind. The worker calls it after the node's
process tree stops, before releasing the lease. If cleanup fails, the node
fails without publishing its output and the worker still returns capacity.

Keep the host UUID in `$XDG_STATE_HOME/dagnet/host_id` (by default
`~/.local/state/dagnet/host_id`) on durable storage shared by the workers on
that host. Never copy it into an image. On ephemeral storage, set a stable
`host_id` UUID at the top of `server.toml` for a built-in worker or under
`[sandbox_worker]` for a remote worker.
A second worker cannot register the same host while its session is live.
If a worker disconnects, its session expires 30 seconds after its last check-in.

## Run published jobs on another host

Install the same DagNet release and Python major and minor version as the
server. Give the host access to the target's artifact store and a writable
working directory. The worker fetches published code and prepares its locked
Python environment. You don't need a project checkout or database credentials.

Each remote worker keeps its own code copies under `.dagnet/worker-snapshots/`.
At startup and hourly while idle, it removes copies unused for seven days.
This leaves outputs and Python environments alone. If the worker reports a
shared `.dagnet/snapshots/` folder, check that no server or other worker uses
it before deleting it. Remote workers never clean that folder automatically.

Save `worker.toml` on the host. Set `slots` to the number of runs the host
can execute at once. Use HTTPS unless the network protects plain HTTP traffic.

```toml
[sandbox_worker]
server = "https://dagnet.example.com"
location = "orders"
target = "local"
slots = 2
```

Set `DAGNET_API_KEY` in the worker's environment to a service account key with
`sandbox_worker.connect` for this location and target. Keep it out of the file.

```bash
dgn sandbox-worker serve --config worker.toml
```

If you rotate the key, restart the worker with the new key after the previous
session expires. Runs still assigned to an expired session fail. Check their
outputs before requesting a rerun. A replacement worker won't replay them.

## Run jobs in order

`orchestration/job_groups/nightly_job_group.toml` runs two jobs as one group:

```toml
name = "nightly_job_group"
description = "Build the orders, then check their count."
jobs = ["orders_only_job", "counted_job"]
```

The server orders the members by lineage. `counted_job` checks what
`orders_only_job` builds, so it starts once `orders_only_job` ends. Each node
must belong to one member only. A group also accepts `pin_version`,
`[dependencies]`, `schedule`, `targets`, `owner`, `overlap` and `job_concurrency_limits`.

To rerun unfinished nodes after a group fails on the server, set `[retry]` in
the group file. `attempts` includes the first run. For example, `attempts = 2`
and `delay_seconds = 30` give the group one more try after 30 seconds. A local
`dgn build` does not repeat the group.

When a member doesn't succeed, the members that wait for it still run, but skip
the nodes downstream of what failed. Set `on_failure = "skip"` under
`[dependencies]`, or under `[dependencies.<member>]` for one member, to skip
those members entirely, or `"run"` to run every node anyway.

On a group's run page, you can cancel a member that is still queued or running.
While the group runs, you can retry a member that failed or was cancelled. Once a
run ends, its **Rerun** menu runs it again, either whole or only what didn't succeed.

## Publish to a configured server

Ask the administrator for the server URL, location ID and target. For a local
example with no existing server, follow [Run a scheduled job](standalone.md).
Set `server` and `location` under `[control]` in `dagnet_project.toml`.
Only `allow_http_login` belongs under `[targets.local.control]`. To override
the project server, set `DAGNET_CONTROL_SERVER` to its HTTPS URL or pass
`--server`. When using an API key, supply the server explicitly through one
of those two options. Set `DAGNET_LOCATION_ID` for the commands below and use
the target configured for that location.

```bash
dgn login --server "$DAGNET_CONTROL_SERVER"
dgn publish --location-id "$DAGNET_LOCATION_ID" --target local --snapshot default
dgn runs --location-id "$DAGNET_LOCATION_ID" --target local --json
```

Confirm the sign-in in your browser. Publishing `default` requires a separate
confirmation and `snapshot.publish` permission. Check the location and target
and review the changed files before approving. The list includes deletions and
omits private settings and runtime files. If the approval request is too large,
commit the changes you intend to publish or ignore generated files, then publish again.

A pipeline uses a publisher key in `DAGNET_API_KEY` instead.
Give it the server URL separately from the project and never pass the key as a flag.

## Try a job without changing the schedule

If the target allows named snapshots, publish your checkout under a name such
as `review`. Schedules and sensors continue to use `default`, which never retires.

```bash
dgn publish --location-id "$DAGNET_LOCATION_ID" --target local --snapshot review
```

The server retires `review` after 30 days without a publish or run. Queued and
running jobs keep it active. To change the period, set `named_snapshot_days`
under `[retention]` in `server.toml` to a positive number of days.

Retirement removes unshared code bundles and verified outputs in the target's
configured store, **including outputs marked `keep`**. The server reports
outputs it cannot verify and leaves them in place. To use the name again,
publish a new generation. You cannot rerun a retired generation.

Open **Locations**, choose the location and check **Last compile** under
**Snapshots**. Select `review` in the snapshot menu and check the name and
version in the top bar before running a job from **Jobs**. To try part of a
job group, open a member job. The whole group runs only on `default`.

## Inspect a scheduled check

Set `RUN_ID` to the `run_id` from `dgn runs`. Read the run before interpreting
an empty log. `runs show` reports `Run output incomplete` when the server
couldn't store all the output, even when the check passed. Remote sandbox
workers keep output on the worker, so `dgn logs` is empty for those runs.
Reading logs requires
`view.evidence` for every node in the run.

```bash
dgn runs show "$RUN_ID" --location-id "$DAGNET_LOCATION_ID" --target local
dgn logs "$RUN_ID" --location-id "$DAGNET_LOCATION_ID" --target local --node check:counted --stream stdout
```

The scheduler keeps finished output for 14 days by default. Set `run_output_days`
under `[retention]` in the server configuration to change it. If you set only
`run_log_days`, output uses that value. Expiring output leaves the run record intact.

The sandbox worker keeps one Python environment per `uv.lock`. The server deletes
an environment 24 hours after a run last started from it, while no run process is running.
Set `unused_environment_hours` under `[retention]` to change it.

Each server checks in every 30 seconds, and the Locations page shows the scheduler's
last check-in. The server keeps check-ins for two days; set `heartbeat_days` under
`[retention]` to change it.
