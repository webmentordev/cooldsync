#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

(cd ui && npx nuxi generate)
cargo build --release
./target/release/cooldsync