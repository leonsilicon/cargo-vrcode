#!/usr/bin/env bash
# Installs what Cargo's test suite needs: the toolchain of this fork, and stable for some tests.
set -euo pipefail

rustup toolchain install stable --profile minimal --no-self-update
rustup toolchain install "$TOOLCHAIN" --profile minimal --no-self-update \
    --component rustfmt,rustc-dev,llvm-tools-preview,rust-docs \
    --target x86_64-apple-darwin,wasm32-unknown-unknown,aarch64-unknown-none
rustup default "$TOOLCHAIN"

# The tests start the `cargo` of rustup from Cargo's home directory. A rustup from Homebrew has it elsewhere, as a
# script for each name, so a link to `rustup` would not be a `cargo`.
bin=${CARGO_HOME:-$HOME/.cargo}/bin
mkdir -p "$bin"
for proxy in cargo rustc rustdoc rustfmt rustup; do
    [ -e "$bin/$proxy" ] || ln -s "$(command -v "$proxy")" "$bin/$proxy"
done
"$bin/cargo" +stable --version | grep '^cargo '
