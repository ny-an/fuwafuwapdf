#!/bin/sh
# Build the Linux binary in Docker (same CPU architecture as the host).
#   sh rust/build-linux.sh   ->  rust/target-linux/release/fuwafuwapdf
set -e
cd "$(dirname "$0")"
docker run --rm -v "$PWD:/src" -v fuwafuwapdf-cargo:/usr/local/cargo/registry \
  -e CARGO_TARGET_DIR=/src/target-linux -w /src rust:slim-bookworm \
  cargo build --release
