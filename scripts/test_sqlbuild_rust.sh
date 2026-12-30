#!/usr/bin/env bash
set -euo pipefail

# Run SQLBuild's orchestration tests with every DagNet crate it uses built from this checkout.
consumer=${1:?Give a SQLBuild checkout}
dagnet=$(cd "$(dirname "$0")/.." && pwd)
cd "$consumer"
# The consumer's lock keeps its pinned DagNet release when this checkout's version differs, so re-resolve those crates onto the patches.
locked=()
for crate in $(cargo metadata --format-version 1 --locked | python3 -c '
import json, sys
print(" ".join(sorted({p["name"] for p in json.load(sys.stdin)["packages"]
                       if (p.get("source") or "").startswith("git+https://github.com/sqlstack-io/dagnet")})))
'); do
    locked+=(-p "$crate")
done
# Maturin also invokes cargo metadata, which doesn't receive its --config flags.
mkdir -p .cargo
test ! -e .cargo/config.toml && test ! -e .cargo/config || exit 1
trap 'rm -f .cargo/config.toml' EXIT
{
    echo '[patch."https://github.com/sqlstack-io/dagnet.git"]'
    for manifest in "$dagnet"/crates/*/Cargo.toml; do
        crate=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -n 1)
        printf '%s.path = "%s"\n' "$crate" "$(dirname "$manifest")"
    done
} > .cargo/config.toml
if ((${#locked[@]})); then
    cargo update "${locked[@]}"
fi
# A DagNet crate still read from git would test the pinned release instead of this change.
cargo metadata --format-version 1 | python3 -c '
import json, sys
pinned = sorted(p["name"] for p in json.load(sys.stdin)["packages"]
                if (p.get("source") or "").startswith("git+https://github.com/sqlstack-io/dagnet"))
if pinned:
    sys.exit(f"DagNet crates still read from git: {pinned}")
'
cargo test -p sqlbuild-orchestration --lib

# Build the Python extension and sqb against the same resolved graph as the Rust tests.
# Only these smoke wheels skip the consumer's dependency optimisation. The test profile above
# and the packages built for distribution keep their normal settings.
printf '\n[profile.dev.package."*"]\nopt-level = 0\n' >> .cargo/config.toml
uv python install 3.12
python=$(uv python find --managed-python 3.12)
for manifest in crates/sqlbuild-{python,cli}/Cargo.toml; do
    time uvx maturin@1.16.0 build --locked --profile dev --manifest-path "$manifest" \
        --interpreter "$python" --out "$PWD/dist"
done
