# Selected-wire caption: native accessibility Group

## Change

The routed selected-wire scope caption now has an explicit AccessKit `Group` role. The pinned GPUI adapter filters generic containers from the native accessibility tree, so `aria_label` and `aria_description` on a generic `div` were absent from AT-SPI even though TestPlatform's accessibility JSON contained them. The caption remains non-focusable and visible as **Length from route · centerlines only**; its accessible name stays concise and its description retains editable material/thermal properties, route-derived length, centerline-only display, and absent component/terminal poses and conductor solids.

The two-size TestPlatform regression locates the caption by its exact accessible label and checks that the same node has role `Group` and the complete description. Existing assertions also verify fully visible bounds, Tab skipping the read-only caption, and unchanged design, camera, run, energy ledger, reports, and plot data.

## Validation

- Focused `bare_conductor_diameter_is_visible_accessible_and_tab_neutral_at_both_sizes` — passed at 1000×700 and 1256×756.
- Full prototype test suite `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 313 passed.
- Strict `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.

The [final source review](caption-accessibility-group-source-review.md) found no source blocker. The [fresh native Wayland retest](caption-accessibility-group-wayland.md) confirms that the explicit Group maps to a nonfocusable AT-SPI Panel with the exact accessible name and complete description at both target sizes; Tab still skips it.
