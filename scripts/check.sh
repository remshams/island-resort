#!/bin/sh
# The checks for every change, on the files in this checkout.
set -eu
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-$PWD/target}

cargo fmt --check
cargo clippy --quiet --locked --all-targets -- -D warnings
cargo machete
cargo test --quiet --locked --workspace --exclude simulation
# Runs the tests of the simulation too.
cargo llvm-cov --quiet --locked --package simulation --lcov --output-path "$target/lcov.info"
cargo crap --package simulation --lcov "$target/lcov.info" --threshold 6 --fail-above --summary

# Changes the rules of the simulation in small ways and fails when no test notices. Only the
# lines that differ from main are tested.
base=$(git merge-base origin/main HEAD)
git diff --no-ext-diff --no-color --src-prefix=a/ --dst-prefix=b/ "$base" -- crates/simulation >"$target/changes.diff"
# /tmp can be small. A shared compiler cache would keep using this folder after its end.
mkdir -p "$target/mutants"
TMPDIR=$target/mutants RUSTC_WRAPPER='' cargo mutants --package simulation \
    --in-diff "$target/changes.diff" --output "$target" --jobs 4 --colors never
