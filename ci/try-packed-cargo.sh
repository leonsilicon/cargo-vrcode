#!/usr/bin/env bash
# Unpacks a release archive and uses the program in it: try-packed-cargo.sh <archive>
set -euo pipefail

directory=$(mktemp -d)
tar -xzf "$1" -C "$directory"
cargo=$directory/cargo
codesign --verify --strict "$cargo"
"$cargo" -vV

# Libraries of the runner are not on other Macs.
if otool -L "$cargo" | tail -n +2 | grep -v '^[[:space:]]*\(/usr/lib/\|/System/\)'; then
    echo "error: linked to libraries that other Macs do not have" >&2
    exit 1
fi

help=$("$cargo" -Z help)
for flag in stable-workspace-ids rust-deps-only critical-path; do
    grep -q -- "-Z $flag " <<< "$help"
done

# The process ends without the usual cleanup: all output must have arrived in a pipe.
packages=$("$cargo" metadata --locked --format-version 1 | jq '.packages | length')
[ "$packages" -gt 100 ]

project=$directory/project
"$cargo" new --quiet "$project"
cd "$project"
export CARGO_VRCODE_STABLE_IDS=1 CARGO_VRCODE_RUST_DEPS_ONLY=1
for _ in 1 2; do
    [ "$("$cargo" run --quiet -Zcritical-path)" = "Hello, world!" ]
done
"$cargo" test --quiet
[ "$("$cargo" build -v 2>&1 | grep -c Fresh)" = 1 ]
