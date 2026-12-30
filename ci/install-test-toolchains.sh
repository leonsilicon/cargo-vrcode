#!/usr/bin/env bash
# Installs what Cargo's test suite needs: the toolchain of this fork, and stable for some tests.
set -euo pipefail

rustup toolchain install stable --profile minimal --no-self-update
rustup toolchain install "$TOOLCHAIN" --profile minimal --no-self-update \
    --component rustfmt,rustc-dev,llvm-tools-preview,rust-docs \
    --target x86_64-apple-darwin,wasm32-unknown-unknown,aarch64-unknown-none
rustup default "$TOOLCHAIN"
