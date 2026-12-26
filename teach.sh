#!/bin/sh
# Labels, trains and measures everything again. Give it a folder with CredData, see docs/pages/measurements.md.
set -eu
data=$(cd "$1" && pwd)
cd "$(dirname "$0")"

rm -rf .seams kintsugi.lock
teach="cargo run --quiet --release --features tune --bin teach --"
$teach labels "$data" | cargo kintsugi label is_secret -
cargo kintsugi freeze is_secret
$teach measure "$data"
