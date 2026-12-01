# Route metric scale — Wayland review fixes

The independent Wayland review found that the bottom-left scale card and the
viewport gesture hint shared the same corner, hiding part of the scale label
and bar at both 1000×700 and 1256×756. The routed-scene gesture hint now sits
84 logical pixels above the bottom edge, leaving a gap above the scale card.
Non-routed V1 previews keep the original hint position.

Routed projects now label the scene `METRIC ROUTE CENTERLINES` and retain the
separate disclosure that component poses, terminal locations, and conductor
diameter are omitted. The compact workbench header reads `Reference scale ·
target plane` for routed projects. V1's compact illustrative preview retains
`Not to scale`; the wider V1 header retains `Illustrative scene · direct wgpu`.
The scale card itself continues to state that it is a target-plane reference
and that perspective scale changes with depth.

Focused UI tests cover routed versus V1 header copy, the route disclosure, and
the gesture-hint vertical offset selected when the metric card is present.
No design, simulation, or camera behavior changed. This was a source-only fix;
fresh source and native Wayland reviews are still required. Synthetic input
failed to establish pointer pass-through or live camera-refresh behavior in
the previous review, so these limitations remain open for the retest.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml` — 193 passed
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed
- `git diff --check` — passed
