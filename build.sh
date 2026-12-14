#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

(cd ui && npm ci && npx nuxi generate)
cargo build --release

echo "Built: target/release/cooldsync"