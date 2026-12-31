#!/bin/sh
# Trains the network from its labels and measures it. Give it a folder with CredData, see docs/pages/measurements.md.
# With `new` behind it, it takes other labels from there first. How good the network gets depends on which ones these happen to be,
# so compare it with the old one before you keep it.
set -eu
data=$(cd "$1" && pwd)
cd "$(dirname "$0")"

teach="cargo run --quiet --release --features tune --bin teach --"
if [ "${2-}" = new ]; then
    rm -rf .nemalite nemalite.lock
    $teach labels "$data" | cargo nemalite label is_secret -
fi
cargo nemalite freeze is_secret
$teach measure "$data"
