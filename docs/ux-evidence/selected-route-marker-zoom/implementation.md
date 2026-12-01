# Selected route marker zoom implementation

## Change

The routed-scene selected-vertex diamond now uses clip-space screen offsets. All 16 marker vertices retain the selected saved route vertex's exact normalized world position. The vertex shader projects that point, expands only clip-space X/Y, and preserves its clip-space Z and W. The marker therefore stays the same size through camera zoom and depth changes while remaining depth-tested and subject to the viewport and near/far clip planes.

Marker dimensions are defined in window-logical pixels: 12 px inner height and 17.4 px including the dark outline. The draw path obtains GPUI's scale factor, converts those logical offsets to backing pixels, and the shader converts backing pixels to NDC using the actual render-target dimensions. At 2× scale, both the backing-pixel offsets and backing viewport dimensions double, leaving the logical size constant. An invalid non-finite or non-positive scale is reported as a draw error.

This is a view-only marker. It does not modify the saved SI route, add conductor thickness, change route picking, or bypass ordinary scene-depth testing.

## Automated coverage

CPU projection regressions emulate the shader's clip-space offset and depth behavior. They measure the inner and outlined marker sizes at logical viewport sizes 1000×700, 1256×756, 700×1000, and 800×800, at 1× and 2× backing scale, zoom settings 0.25, 0.5, 1, and 3, and center depths 0.06, 0.2, 1, 20, and 99 display units. Expected projected heights are 12.00±0.01 logical pixels and 17.4±0.02 logical pixels.

Additional tests place the center at the right viewport edge and check that the two sides straddle and are clipped by that edge, verify that the marker obeys the 0.05 and 100 display-unit near/far planes, and assert all marker vertices preserve the center's projected depth and exact world position. Existing tests continue to cover saved-vertex selection, wrong roles/indices, and camera-focus behavior.

## Validation

- `rustfmt --edition 2021 --check prototypes/workbench-ui/src/viewport.rs` — passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml` — 185 passed, 0 failed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `git diff --check` — passed.

The updated application launched and rendered successfully under native Hyprland Wayland at scale 1. The independent UX pass verified P70 at 1000×700 and 1256×756 at both camera distance limits; its inner marker measured 12–13×12 logical pixels and remained screen-aligned through a +X snap. The exact captures and limitations are recorded in [the Wayland review](wayland-critic.md). That route-only fixture contains no separate solid foreground object, so live object occlusion was not demonstrated. P2 #5 is complete for marker sizing; do not treat it as evidence of native high-DPI scaling or separate-object occlusion.
