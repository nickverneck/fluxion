# Compact scroll overflow cues: implementation and follow-up

## Initial measured cues

The Design hierarchy and Properties panels derive direction cues from the current scroll offset and maximum offset after child prepaint. The range is clamped to its measured extent; up to 1 logical pixel is treated as layout-rounding residue. The pinned cue reports `↓ More`, `↑ More`, or `↕ More`, and a Workbench redraw is scheduled only when its direction changes. Resizing clears stale direction before the new panel geometry is measured.

## Compact Properties cue refinement

The initial native Wayland critique found the 1000×700 Properties title-adjacent glyph ambiguous beside icon-only Up/Down controls. At the existing 210 px Properties width, the same heading row now uses the text `↓ More`, `↕ More`, or `↑ More`, based on measured offset and scroll boundary. This adds no row or panel height. At wider widths, the existing `Scroll` text and direction marker remain.

To fit the cue while preserving the selected role and the scroll controls, only the visual conductor title is shortened at widths up to 210 px: `Outbound` and `Return`. At wider widths the full visual titles are `Outbound wire` and `Return wire`. The accessible selected-title name always remains the full role title (`Outbound wire` or `Return wire`); no accessibility label is shortened. The heading's duplicate direction `aria_description` was removed. One full-word direction instruction remains on the inline cue's AccessKit Note. Automated tree coverage checks that the exact cue is exposed once when TestPlatform provides its tree. AT-SPI and screen-reader announcement behavior were not verified and are not claimed.

No Properties content or reveal target was removed or moved. TestPlatform layout coverage checks the heading, cue, and scroll controls fit without overlap at 210 px; the pinned heading remains above the scrolled body at 1000×700 and 1256×756. Existing reveal and focused-editor coverage remains enabled, including wire Material, gauge, and Apply access.

## Validation

Commands were run from `/tmp/electrocad-p2-47-cue-refinement` with `CARGO_TARGET_DIR=/tmp/electrocad-p2-47-worktree/prototypes/workbench-ui/target` to reuse the existing build cache.

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: passed, 402 passed, 0 failed, 0 ignored.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings`: passed.
- `cargo build --release --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check`: passed.
- `git diff --check`: passed.

The full TestPlatform run validates modeled layout and interaction behavior; it is not a native Wayland walkthrough. A fresh source review found no blocker; see the [initial source review](source-review.md) and [refinement source review](refinement-source-review.md). A fresh native Hyprland Wayland critique found no remaining visual blocker at 1000×700 and 1256×756; see the [initial walkthrough](wayland-critic.md) and [refinement walkthrough with captures](refinement-wayland/report.md). The refinement walkthrough reached all four roles and the wire Material, AWG 12, and Apply controls, observed the direction cue at the scroll boundaries, confirmed the selected title stayed visible, and found same-value Apply left project/run state unchanged. It used compositor-injected keyboard and virtual wheel events. Physical-device input, AT-SPI exposure, and screen-reader announcements remain unverified; the walkthrough used scale 1 on one 3840×2160 monitor.
