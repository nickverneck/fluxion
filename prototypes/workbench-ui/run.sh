#!/usr/bin/env bash
set -euo pipefail

readonly app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly repo_root="$(cd "$app_dir/../.." && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo_root/target/workbench-ui}"
export TMPDIR="$CARGO_TARGET_DIR/tmp"
mkdir -p "$TMPDIR"

if ! rustup toolchain list | rg -q '^1\.97\.1'; then
    echo "Rust 1.97.1 is required by this pinned GPUI/wgpu prototype." >&2
    exit 1
fi

feature_args=()
if [[ "${ELECTROCAD_FRAME_PACING_DIAGNOSTICS:-}" == "1" || "${ELECTROCAD_FRAME_PACING_DIAGNOSTICS:-}" == "true" ]]; then
    feature_args+=(--features frame-pacing-profiler)
fi

cargo +1.97.1 run --manifest-path "$app_dir/Cargo.toml" "${feature_args[@]}" -- "$@"
