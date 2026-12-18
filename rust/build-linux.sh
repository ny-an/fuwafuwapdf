#!/bin/sh
# Build the Linux binary in Docker (same CPU architecture as the host).
#   sh rust/build-linux.sh   ->  rust/target-linux/release/fuwafuwapdf
set -e
cd "$(dirname "$0")"
docker run --rm -v "$PWD:/src" -v fuwafuwapdf-cargo:/usr/local/cargo/registry \
  -e CARGO_TARGET_DIR=/src/target-linux -w /src rust:slim-bookworm \
  sh -c 'apt-get update -qq >/dev/null && apt-get install -y -qq pkg-config libfontconfig1-dev >/dev/null && cargo build --release'
