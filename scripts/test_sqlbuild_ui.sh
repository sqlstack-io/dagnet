#!/usr/bin/env bash
set -euo pipefail

# Type-check, test and build SQLBuild's app with dagnet-ui and ui-kit from this checkout, so a change to a shared view
# that breaks SQLBuild fails here rather than after a release.
consumer=${1:?Give a SQLBuild checkout}
dagnet=$(cd "$(dirname "$0")/.." && pwd)
cd "$consumer/ui"
npm ci
for package in dagnet-ui ui-kit; do
    rm -rf "node_modules/@sqlstack/$package"
    # A copy without this checkout's own node_modules, so SQLBuild's dependencies resolve as they do when installed.
    mkdir -p "node_modules/@sqlstack/$package"
    tar -C "$dagnet/ui/packages/$package" --exclude=node_modules -cf - . | tar -C "node_modules/@sqlstack/$package" -xf -
done
npm run check
npm test
npm run build

# Exercise shared views in Chromium using the consumer's layout fixtures and preview.
spec=$(mktemp e2e/lineage-text-XXXXXXXX.spec.ts)
trap 'rm -f "$spec" "$status_spec"' EXIT
status_spec=$(mktemp e2e/status-XXXXXXXX.spec.ts)
cp "$dagnet/scripts/lineage-text.spec.ts" "$spec"
cp "$dagnet/scripts/status.spec.ts" "$status_spec"
if [[ -z ${CHROME_PATH:-} ]]; then npx playwright install chromium --only-shell; fi
npx playwright test --project=layout "$spec" "$status_spec"
# The pinned group-run fixture expects the folder to show 1 running, 1 ok and 158 waiting in words.
npx playwright test --project=layout group-run.spec.ts -g 'folder cards count its waiting nodes'
