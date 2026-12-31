#!/usr/bin/env bash
# Exercise both images in a fresh Compose project, never an operator's installation.
set -euo pipefail
project=$(python -c 'import uuid; print(uuid.uuid4().hex)')
export COMPOSE_PROJECT_NAME="dagnet-test-$project"
build_log=$(mktemp)
trap 'rm -f "$build_log"; docker compose down --volumes' EXIT
# Docker can see an older PyPI index than the host. Never repeat runtime checks.
for attempt in {1..4}; do
    if docker compose build 2>&1 | tee "$build_log"; then break; fi
    if [[ ${DAGNET_SOURCE:-release} != release || -z ${DAGNET_VERSION:-} || ! ${PYPI_RETRY_UNTIL:-} =~ ^[0-9]+$ ]] ||
        (( attempt == 4 || EPOCHSECONDS + 10 >= PYPI_RETRY_UNTIL )); then
        exit 1
    fi
    awk -F 'ERROR: No matching distribution found for ' -v spec="dagnet==$DAGNET_VERSION" \
        'NF == 2 && $2 == spec { found = 1 } END { exit !found }' "$build_log" || exit 1
    echo "Waiting for Docker to see dagnet $DAGNET_VERSION on PyPI ($attempt/4)"
    sleep 10
done
location=$(docker compose run --rm -T --no-deps server admin create-location orders --json | jq -er .location_id)
export DAGNET_LOCATION_ID="$location"
docker compose up --no-build -d --wait server
admin() { docker compose exec -T server dgn admin "$@"; }
token=$(admin issue-location-token "$location" --expires-at "$(date -u -d '+1 hour' +%FT%TZ)")
export DAGNET_LOCATION_TOKEN="$token"
docker compose up --no-build -d --wait location
scope=(--location-id "$location" --target local)
key=$(admin create-service-account orders-deploy --role publisher "${scope[@]}")
export DAGNET_API_KEY="$key"
timeout 90 docker compose exec -T -e DAGNET_API_KEY location dgn publish "${scope[@]}" --snapshot default
admin disable-service-account orders-deploy
reader=$(admin create-service-account orders-reader --role viewer)
export DAGNET_API_KEY="$reader"
for attempt in {1..75}; do
    runs=$(docker compose exec -T -e DAGNET_API_KEY location dgn runs "${scope[@]}" --json)
    if jq -e 'any(.[]; .job_key == "orders_job" and .origin == "schedule" and .status == "success")' <<<"$runs" >/dev/null; then
        echo 'Scheduled orders job succeeded in Compose.'
        exit 0
    fi
    if jq -e 'any(.[]; .status == "failed")' <<<"$runs" >/dev/null; then break; fi
    sleep 2
done
echo 'The scheduled orders job did not succeed.' >&2
exit 1
