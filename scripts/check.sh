#!/bin/sh
# The checks for every change, on the files in this checkout.
set -eu
cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --quiet --locked --all-targets -- -D warnings
cargo machete
cargo test --quiet --locked
