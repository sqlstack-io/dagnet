#!/usr/bin/env bash
set -euo pipefail

# Run SQLBuild's orchestration tests with every DagNet crate it uses built from this checkout.
consumer=${1:?Give a SQLBuild checkout}
dagnet=$(cd "$(dirname "$0")/.." && pwd)
source='https://github.com/sqlstack-io/dagnet.git'
patches=()
for manifest in "$dagnet"/crates/*/Cargo.toml; do
    crate=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -n 1)
    patches+=(--config "patch.\"$source\".$crate.path=\"$(dirname "$manifest")\"")
done
cd "$consumer"
# A DagNet crate still read from git would test the pinned release instead of this change.
cargo metadata --format-version 1 "${patches[@]}" | python3 -c '
import json, sys
pinned = sorted(p["name"] for p in json.load(sys.stdin)["packages"]
                if (p.get("source") or "").startswith("git+https://github.com/sqlstack-io/dagnet"))
if pinned:
    sys.exit(f"DagNet crates still read from git: {pinned}")
'
cargo test "${patches[@]}" -p sqlbuild-orchestration --lib
