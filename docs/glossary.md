# DagNet glossary

Use the [server setup](standalone.md) to run scheduled jobs and the
[project guide](projects.md#limit-simultaneous-jobs) to limit work across runs.

| Term | Meaning |
| --- | --- |
| Job | A named selection of work. Each execution of a job is a run. |
| Server | The process that owns the control database and serves the API. A single-machine setup includes a sandbox worker on the same machine. |
| Scheduler | The part of the server that queues scheduled work and decides which claims can proceed. Only one scheduler leads at a time. |
| Worker | A long-lived process that checks in with the server and claims work for a limited time. |
| Location | A registered project. Each target can have its own published snapshot. |
| Location worker | Serves project code for a location and target. Start it with `dgn location-worker serve`. |
| Sandbox worker | Claims runs and starts a run process for each one. `slots` limits how many runs it can handle at once. |
| Launch type | How a sandbox worker starts a run: a local process or a Docker container. |
| Sandbox | The environment in which a run process executes the job. |
| Pool | A label for a group of workers. DagNet does not route jobs by pool. |
| Job concurrency limit | A named number of slots shared across runs for a location and target. Set `[job_concurrency_limits]` in the project and request slots in jobs or groups. |
| Job concurrency cap | A server restriction that can lower a project limit. Set `job_concurrency_caps` on a local or Docker sandbox worker in `server.toml`. |
| Concurrency | How many steps can run at once inside one run. For example, `dgn build --concurrency 2` allows two steps at once. |
