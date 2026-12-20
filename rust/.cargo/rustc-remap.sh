#!/bin/sh
# rustc wrapper (set in .cargo/config.toml): builds must not record where they were made.
# Paths on this machine are rewritten in panic messages and debug info:
#   the project → /bsr, Cargo's registry → /cargo, rustup → /rustup, anything else in $HOME → /home
# (rustc applies the last matching mapping, so the general one comes first.)
rustc="$1"
shift
proj="$(cd "$(dirname "$0")/../.." && pwd -P)"
exec "$rustc" "$@" \
  --remap-path-prefix="$HOME=/home" \
  --remap-path-prefix="${RUSTUP_HOME:-$HOME/.rustup}=/rustup" \
  --remap-path-prefix="${CARGO_HOME:-$HOME/.cargo}=/cargo" \
  --remap-path-prefix="$proj=/bsr"
