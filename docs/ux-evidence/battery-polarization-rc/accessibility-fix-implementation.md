# Battery polarization inspector accessibility implementation

## Change

The Battery inspector now renders the `Polarization RC` and `Battery model
limits` summary rows as named, nonfocusable AccessKit Groups. The branch
description identifies the enabled/disabled state, Rp and Cp values with SI
units when enabled, and the initial `Vp(0) = 0 V` condition. Both states name
the flat nominal OCV, discharge-only, single optional RC branch limits. The
limits row also explicitly excludes charging/current reversal,
SOC-dependent OCV, and electrochemical cell behavior. The visible summary and
read-only controls are unchanged; no physical model, project, run, or ledger
state changes.

## Validation

- The new TestPlatform case checks active and disabled description copy and
  named-row behavior at 1000×700 and 1256×756. This TestPlatform build returns
  no AccessKit tree, so the test verifies the exact strings attached to the
  runtime rows when tree inspection is unavailable; live group role, name,
  description, and focus order remain for the native Wayland recheck.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`:
  398 tests passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` passed.
- Workbench formatting check and `git diff --check` passed.

## Reviews

Fresh source review passed. Native Wayland verified active and disabled AT-SPI
descriptions, nonfocusable nodes and Tab order, and readable layout at both
1000×700 and 1256×756. The live GPUI Group role is exposed by the AT-SPI bridge
as a `panel` node. See [source review](accessibility-fix-source-review.md) and
[native review](accessibility-fix-wayland/report.md). The 398-test count above
is from this implementation snapshot; the final Workbench snapshot passes 399
feature-enabled tests as recorded in the [sample-voltage report](sample-voltage-implementation.md).
