#!/usr/bin/env bash
# desktop-rune 质量门禁：与 CI 等价的最小集合。
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
