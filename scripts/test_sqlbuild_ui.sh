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
npm run build -- --sourcemap

# Exercise shared views in Chromium using the consumer's layout fixtures and preview.
specs=()
trap 'rm -f "${specs[@]}"' EXIT
for name in lineage-text status run-events folder-click plan-width phone-rows; do
    spec=$(mktemp "e2e/$name-XXXXXXXX.spec.ts")
    specs+=("$spec")
    cp "$dagnet/scripts/$name.spec.ts" "$spec"
done
if [[ -z ${CHROME_PATH:-} ]]; then npx playwright install chromium --only-shell; fi
# Run the consumer's mock layouts too, with its own card defaults (Kind off).
npx playwright test --project=layout
npx playwright test --project=budgets
