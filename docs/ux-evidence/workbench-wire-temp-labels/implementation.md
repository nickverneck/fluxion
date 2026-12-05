# Dashboard wire-temperature labels — implementation report

Date: 2026-12-04

## Change

The dashboard now shows `Outbound` and `Return` on separate rows, each beside
its own temperature and `°C` unit. The wire-temperature tile's accessible name
includes the sample scope and both role/value/unit pairs, for example:

```text
FINAL WIRE TEMP · Outbound wire temperature 25.00 °C · Return wire temperature 34.95 °C
```

The two values still come from the `ResultSnapshot` endpoint; navigating to an
earlier Results sample does not relabel or replace the dashboard endpoint. A
missing result keeps both role labels and displays `— °C`. The tile uses compact
text, padding, and gaps to keep both rows in the existing simulation strip.

## Validation

- TestPlatform renders the two asymmetric values at 1000×700 and 1256×756,
  checks each row stays inside the tile, checks the tile stays inside the
  metrics strip and window, and checks the rows do not overlap.
- The accessibility tree contains the full `FINAL`, Outbound, Return, value,
  and unit label before and after selecting an earlier Results sample.
- Pure regressions check both temperature orderings, the no-result state, and
  `LATEST` scope for paused and canceled snapshots.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --bin electrocad-workbench-prototype`
  — 314 passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml --bin electrocad-workbench-prototype` — passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` — passed.
- `cargo fmt --all -- --check` — passed.
- `git diff --check` — passed.

## Native screenshot and remaining review

The rebuilt app launched natively on Hyprland Wayland (`xwayland=false`). The
available floating client remained 1891×2116. The captured empty-result
dashboard shows both role labels and placeholder units in the native UI:
[native screenshot](native-empty-dashboard-1891x2116.png). This capture does
not contain asymmetric nonzero values.

I attempted to resize the floating client through the available Hyprland Lua
resize dispatcher, but it remained 1891×2116. The app was closed and focus
returned to the existing Ghostty window. A fresh native Wayland critic still
needs to verify nonzero asymmetric temperatures, the compact 1000×700 and
1256×756 layouts, and pause/cancel/new-run transitions. Physical input and
screen-reader output were not tested.
