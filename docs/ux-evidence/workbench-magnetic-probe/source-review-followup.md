# Workbench magnetic probe follow-up source review

Review date: 2026-12-05  
Scope: independent review of the corrected, uncommitted Results-side analytical magnetic-field probe in `prototypes/workbench-ui/src/main.rs`. This follow-up checked the three findings in `source-review.md` and reran the default and TestPlatform configurations. No production source or backlog files were changed for this review.

## Prior findings

All three prior findings are closed in the reviewed source snapshot:

1. **Default test fixture dependency:** `magnetic_probe_preview_tests::reports` now builds three reports through `demonstration_model` and `step` locally (`main.rs:30493–30536`). The module is gated only by `#[cfg(test)]`, so plain tests do not refer to the `gpui-test-support`-gated route inspector fixture. Plain `cargo test` and `cargo check --all-targets` both pass.
2. **Arrow keys on an unselected direction group:** the focused option is captured by each radio's key handler and `magnetic_probe_direction_after_arrow(focused_direction)` switches to the other option (`main.rs:19646–19662`, `19748–19851`). The TestPlatform regression starts both groups at `[None, None]` and verifies Left and Right from focused Along select and focus Against for both routes (`main.rs:27097–27169`).
3. **Space activation:** each custom `RadioButton` key handler explicitly recognizes `"space"` and `" "`, selects its focused option, maintains focus, and prevents default handling (`main.rs:19844–19861`). TestPlatform checks Space selects each option in each initially unselected group (`main.rs:27140–27168`).

## Physics and result semantics

The displayed result is computed from the saved `ProjectGeometry` outbound and return polylines and the current in the normalized selected retained `StepReport` (`main.rs:1077–1139`, `6224–6258`). The direction controls explicitly assign positive or negative conventional current relative to stored vertex order. The UI does not infer electrical terminal connectivity. The called sampler is the engine's finite-segment Biot–Savart implementation (`crates/electromagnetics/src/lib.rs:185–196`, `430–455`).

The independent reference test uses two length-2 m parallel finite segments at `x = ±0.05 m`, samples at the origin, and assigns opposite directions. For one segment it uses

```text
μ₀ I / (4π a) · 2h / hypot(a, h)
```

then doubles the value for the symmetric return segment. This corresponds to the right-hand-rule sign for conventional current and the finite straight-segment Biot–Savart closed form. It checks the primary component to `1e-12` relative error and the symmetry-zero components to `1e-14` of the expected field. Additional tests cover sign reversal, equal-direction cancellation, selected-report current scaling, and an on-wire singularity that remains an explicit `FieldError` rather than becoming zero (`main.rs:30590–30683`). These tolerances are appropriate for a well-scaled closed-form comparison where only floating-point evaluation and summation order should differ.

The card labels its result as an analytical probe and exposes its assumptions in the accessible description: ideal zero-radius filament routes in vacuum, selected report current treated as steady at the report endpoint, no terminal-connectivity validation, and no induction or transient Maxwell solution (`main.rs:20037–20044`). Non-finite coordinates are rejected as SI meters, and a singular sample is reported unavailable. No field solver or induced voltage is implied.

## Cache, geometry changes, and rendering

The preview cache key contains project and geometry revisions, visible run ID, selected sample, selected report time and current bit patterns, coordinate strings, route directions, and geometry availability (`main.rs:1058–1070`, `6230–6258`). Repeated Results renders with an identical key return the cached preview; changed probe inputs and report/project/geometry identities recompute it. Unit coverage checks both reuse and invalidation for each key input (`main.rs:30710–30831`). Project loading advances the geometry revision, as do successful saved route-point and route-topology edits (`main.rs:6993–6997`, `8062–8066`, `8164–8168`). Saving merely reassigns a clone of the current geometry and does not change its contents.

This is a very small two-route, one-observation calculation, so synchronous evaluation in the Results render path is bounded and inexpensive. The cache test confirms the expensive sampler closure is not called again on a stable redraw.

## Coordinate editor and accessibility

The three editable coordinates have axis-specific `TextInput` accessible roles, names, SI-meter descriptions, and current values (`main.rs:19678–19744`). The route controls expose `RadioGroup`/`RadioButton` roles, route-specific names, selected state, roving Tab stops, focus cues, and accessible descriptions that explain vertex-order semantics (`main.rs:19748–19891`). Field components are named with their values and tesla units (`main.rs:19896–19915`). The TestPlatform accessibility tree check confirms the model limitations and coordinate name when the tree is available (`main.rs:27080–27094`).

The editor remains a custom lightweight control: it supports digits, decimal point, signs, exponent characters, Backspace, Delete, and Control/Platform+A, but does not implement caret navigation, partial selection, or paste (`main.rs:6262–6288`). It is sufficient for end-appending or replacing the small coordinate strings, but does not yet behave like a full native text field.

## Layout and focus coverage

The feature-enabled TestPlatform test verifies all seven probe controls are inside the card, the Results viewport, and the window, with no pairwise overlap, at both **1000×700** and **1256×756** (`main.rs:26835–26923`). It exercises coordinate Tab order, each radio group's single selected Tab stop, arrow wrap and focus movement, coordinate editing, selected-sample recomputation, and the unselected-group/Space path. Both requested sizes and the initial unselected keyboard regression passed.

This is source and TestPlatform verification. It does not establish Linux Wayland screen-reader output or native GPU/window behavior; a live native UI/UX pass remains useful for visual focus, scrolling, and spoken semantics.

One small cross-project state risk remains: direction choices live in transient `Workbench` state and are not cleared when another project is loaded. The revision invalidates the field cache, but explicit direction selections can carry into the newly loaded project's routes. Clearing them on project load would make the new project's sign convention visibly unconfigured again. This is a non-blocking UX follow-up, not a field-calculation or cache correctness failure.

## Validation

| Command | Result |
|---|---|
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` | Passed: 303 tests |
| `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` | Passed |
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --quiet` | Passed: 342 tests |
| `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` | Passed |
| `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check` | Passed |

No blocking regression was found. The prior plain-test compile failure, initial unselected arrow navigation, and Space activation findings are resolved. Remaining review limits are the custom editor's reduced text-editing behavior, transient direction choices surviving project replacement, and the lack of a live native accessibility/UI session in this source review.
