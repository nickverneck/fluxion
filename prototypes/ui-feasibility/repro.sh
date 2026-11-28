#!/usr/bin/env bash
set -euo pipefail

readonly interop_repo="https://github.com/bite-gpui/gpui_interop.git"
readonly interop_rev="bb8592593cc2255dc3f5da76aa4437193f27c9ee"

mode="${1:---check}"
if [[ $# -gt 1 ]] || [[ "$mode" != "--check" && "$mode" != "--build" && "$mode" != "--run-bevy" && "$mode" != "--run-wgpu" ]]; then
    echo "usage: $0 [--check|--build|--run-bevy|--run-wgpu]" >&2
    exit 2
fi

if ! rustup toolchain list | rg -q '^1\.97\.1'; then
    echo "Rust 1.97.1 is required by this pinned Bevy/wesl dependency graph." >&2
    exit 1
fi

if [[ -n "${ELECTROCAD_FEASIBILITY_DIR:-}" ]]; then
    work_dir="$ELECTROCAD_FEASIBILITY_DIR"
    if [[ -e "$work_dir" && -n "$(find "$work_dir" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
        echo "ELECTROCAD_FEASIBILITY_DIR must be absent or empty: $work_dir" >&2
        exit 1
    fi
    mkdir -p "$work_dir"
else
    work_dir="$(mktemp -d "${TMPDIR:-/tmp}/electrocad-ui-feasibility.XXXXXX")"
fi

git clone --quiet "$interop_repo" "$work_dir"
git -C "$work_dir" checkout --quiet --detach "$interop_rev"

# The prototype repo tracks the Bite-GPUI core as a sibling working tree. Replace those local
# paths with the exact published packages so this experiment is independent of sibling checkouts.
python3 - "$work_dir" <<'PY'
from pathlib import Path
import sys

root = Path(sys.argv[1])
manifest = root / "Cargo.toml"
text = manifest.read_text()
replacements = {
    'gpui = { path = "../bite-gpui/crates/gpui", default-features = false }':
        'gpui = { package = "bite-gpui", version = "=1.25.203", default-features = false }',
    'gpui_engine = { path = "../bite-gpui/crates/gpui_engine" }':
        'gpui_engine = { package = "bite-gp-engine", version = "=1.25.203" }',
    'gpui_wgpu = { path = "../bite-gpui/crates/gpui_wgpu" }':
        'gpui_wgpu = { package = "bite-gp-wgpu", version = "=1.25.203" }',
    'gpui_windows = { path = "../bite-gpui/crates/gpui_windows" }':
        'gpui_windows = { package = "bite-gp-windows", version = "=1.25.203" }',
    'wgpu = "30.0.1"': 'wgpu = "=30.0.2"',
}
for old, new in replacements.items():
    if old not in text:
        raise SystemExit(f"expected workspace manifest text not found: {old}")
    text = text.replace(old, new, 1)
manifest.write_text(text)

bevy_manifest = root / "examples/interop_bevy/Cargo.toml"
text = bevy_manifest.read_text()
old = 'bevy = { version = "0.20.0",'
new = 'bevy = { version = "=0.20.1",'
if old not in text:
    raise SystemExit("expected Bevy dependency declaration not found")
bevy_manifest.write_text(text.replace(old, new, 1))

# The pinned demo commit predates the three newer SurfaceEvent variants. Ignore those events in
# both viewport handlers; pointer movement, drag and scroll behavior used by the demos is retained.
for source in (
    root / "examples/interop_bevy/src/main.rs",
    root / "examples/interop_wgpu/src/main.rs",
):
    text = source.read_text()
    old = """                SurfaceEvent::PointerUp { .. } => {
                    grab.set(false);
                    last.set(None);
                }
            }
"""
    new = """                SurfaceEvent::PointerUp { .. } => {
                    grab.set(false);
                    last.set(None);
                }
                SurfaceEvent::PointerEnter { .. }
                | SurfaceEvent::PointerLeave { .. }
                | SurfaceEvent::Scroll { .. } => {}
            }
"""
    if old not in text:
        raise SystemExit(f"expected SurfaceEvent match not found in {source}")
    source.write_text(text.replace(old, new, 1))

# Discard the source repo's stale lockfile after replacing its local package graph.
(root / "Cargo.lock").unlink(missing_ok=True)
PY

cd "$work_dir"
echo "Prototype checkout: $work_dir"
echo "Pinned source: gpui_interop $interop_rev"
case "$mode" in
    --check) cargo +1.97.1 check -p interop_bevy -p interop_wgpu ;;
    --build) cargo +1.97.1 build -p interop_bevy -p interop_wgpu ;;
    --run-bevy) cargo +1.97.1 run -p interop_bevy -- --stats ;;
    --run-wgpu) cargo +1.97.1 run -p interop_wgpu -- --stats ;;
esac
