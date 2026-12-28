# Run a scheduled job with Docker Compose

Run the [orders project](../crates/dagnet-cli/tests/dispatch/orders) on one machine.
Every minute, the server's built-in sandbox worker starts a task process to read
an order count and check that it equals 17. Each task process runs one job and exits.

Use a fresh checkout of a [DagNet release](https://github.com/sqlstack-io/dagnet/releases)
with this guide. From the repository root, run the commands in one Bash shell with
Docker Compose v2, Git, GNU `date` and `jq`. Keep port 8000 free.

```bash
export DAGNET_VERSION="$(git describe --tags --exact-match | sed 's/^v//')"
export COMPOSE_PROJECT_NAME=dagnet-orders
docker compose build
```

Both images install the matching wheel from PyPI. The [server](../deploy/server.toml)
owns the SQLite database, snapshot files and task process directory. The location serves
the project and reads snapshots. It shares the server's loopback network, so only
use this setup with code you trust. The host port binds to `127.0.0.1`.

## Register the location

Create `orders` once, before starting the server. The `[[sandbox_workers.local]]`
entry in `server.toml` names this location. The `local` launch type runs the task
process inside the server container, which serves as its sandbox. Set
`max_task_processes` to limit how many runs can execute at once. Save the returned
location ID for subsequent starts.

```bash
location=$(docker compose run --rm -T --no-deps server admin create-location orders --json | jq -er .location_id)
export DAGNET_LOCATION_ID="$location"
docker compose up --no-build -d --wait server
admin() { docker compose exec -T server dgn admin "$@"; }
token=$(admin issue-location-token "$location" --expires-at "$(date -u -d '+1 hour' +%FT%TZ)")
export DAGNET_LOCATION_TOKEN="$token"
docker compose up --no-build -d --wait location
```

The token lasts an hour. To renew it, repeat the last three commands. Keep tokens
and service keys out of files, terminal output and shared Compose configuration dumps.

## Publish the schedule

Give the publisher access only to this location and target. Disable the account
after publication. The schedule keeps running from the published `default` snapshot.

```bash
scope=(--location-id "$location" --target local)
key=$(admin create-service-account orders-deploy --role publisher "${scope[@]}")
export DAGNET_API_KEY="$key"
docker compose exec -T -e DAGNET_API_KEY location dgn publish "${scope[@]}" --snapshot default
admin disable-service-account orders-deploy
unset key DAGNET_API_KEY
```

## Check the run

Use a separate viewer key. Repeat the last command after the next UTC minute if
the list is empty. Look for `orders_job` with `origin` set to `schedule` and
`status` set to `success`. If the check fails, inspect `docker compose logs server`.

```bash
reader=$(admin create-service-account orders-reader --role viewer)
export DAGNET_API_KEY="$reader"
docker compose exec -T -e DAGNET_API_KEY location dgn runs "${scope[@]}" --json
```

Stop the schedule by stopping the services. `down` preserves the database and
files. Add `--volumes` only to permanently discard this example's history and data.

```bash
admin disable-service-account orders-reader
docker compose down
unset reader DAGNET_API_KEY DAGNET_LOCATION_TOKEN token
```
