# Selected-wire scope caption: compact layout fix

## Change

The route-backed wire inspector now uses the concise visible caption **Length from route · centerlines only**. At the tested 1000×700 and 1256×756 sizes, this keeps the caption entirely inside the Properties scroll viewport. Its accessible description preserves the full scope: material, conductor size, initial temperature, shared ambient temperature, and convection are editable; route length is derived; the viewport shows centerlines only and does not render component or terminal poses or conductor solids.

The caption remains read-only. The regression extends the existing TestPlatform inspector check at both sizes to assert fully visible bounds, the concise accessible name, the full accessible description, no added Tab stop, and unchanged design, camera, run, ledger, reports, and plot data.

## Validation

- Focused `bare_conductor_diameter_is_visible_accessible_and_tab_neutral_at_both_sizes` — passed at 1000×700 and 1256×756.
- Full prototype test suite `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 313 passed.
- Strict `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.
- Fresh native Wayland confirmed the visible caption fits at both sizes, but also found the generic caption container and its ARIA text missing from AT-SPI. The [explicit Group-role fix](caption-accessibility-group-implementation.md) and [final native retest](caption-accessibility-group-wayland.md) resolve that follow-up.

The triggering native observation is documented in the [copy-correction retest](copy-correction-wayland.md).
