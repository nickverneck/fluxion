# Workbench magnetic probe source review

Review scope: the uncommitted magnetic-field probe Results card in `prototypes/workbench-ui/src/main.rs`, reviewed independently on 2026-12-05. No production source was changed during this review. The validation and line references below record the source snapshot when the review ran; a follow-up implementation agent is now editing the shared checkout.

## Findings

### P1 — Default test configuration does not compile

`magnetic_probe_preview_tests` is gated only by `#[cfg(test)]`, but its `reports` fixture calls `route_inspector_visibility_layout_tests::completed_result_with_three_samples()` (review snapshot `src/main.rs:30441–30443`). That fixture module requires both `test` and the `gpui-test-support` feature (`src/main.rs:24091`). As a result, plain `cargo test` and `cargo check --all-targets` fail with E0433 at `main.rs:30443` unless the feature is enabled. The feature-enabled suite passes. The fixture should be local to the preview tests, or the preview test module should use a matching feature gate.

### P2 — Arrow keys do not advance an initially unselected radio group

Both route-direction groups start as `[None, None]`; their first Along option is the sole Tab stop (`src/main.rs:19646–19651`). The arrow helper returns Along for `None` (`src/main.rs:19654–19664`), and the handler reads the selected state instead of the focused option (`src/main.rs:19848–19861`). Thus Left/Right from the initially focused Along option selects Along and keeps focus there instead of reaching Against. Existing visual keyboard tests install both directions before testing arrows, so this path is not covered. Derive movement from the focused option and test arrow navigation from the unselected initial state.

The controls are custom `div` elements with `RadioButton` roles (`src/main.rs:19801–19835`). Their key handler covers arrows and Tab but not Space (`src/main.rs:19848–19870`). Add Space activation and a test unless GPUI supplies native activation for these custom elements; the source does not show such a native control.

## Source review

The sampler reads the authoritative saved `ProjectGeometry` route polylines and the `current` from the normalized selected `StepReport`. It creates two explicit contributions and maps each selected conventional-current direction to `+current` or `-current` relative to the stored route vertex order. It does not use renderer coordinates or infer terminal connectivity.

The independent finite-segment reference test uses two symmetric routes at `x = ±0.05 m`, each spanning `z = -1 m` to `+1 m`, sampled at the origin. For one route it evaluates

```text
μ₀ I / (4π a) · 2h / hypot(a, h)
```

and doubles that for the oppositely oriented parallel return route. The expected sign follows `u × ρ` for conventional current. The test allows `1e-12` relative error for the primary component and bounds the symmetry-zero components at `1e-14` of the expected field. This agrees with the engine’s documented finite straight-segment Biot–Savart formula and is tight enough for evaluation-order noise in this small, well-scaled case.

Input coordinates are parsed as finite `f64` SI meters and validated through `Point3::from_meters`. A singular on-segment probe retains `FieldError::ObservationOnWireSegment`; errors are rendered as unavailable, with explicit copy that no zero value is substituted. The magnitude uses chained `hypot` and suppresses the metric display if the magnitude is not representable.

The cache key includes project and geometry revisions, run ID, selected sample index, selected report time/current bit patterns, coordinate strings, directions, and geometry availability. The field sampler is called from the Results render path, but the cache wrapper returns the stored status on redraw when this key is unchanged. Unit coverage verifies one computation followed by reuse and a recomputation after each input/result/revision change. Project load and successful route point/topology edits advance the geometry revision; those are the production paths that mutate saved geometry.

Probe coordinates, selected directions, and cache are Workbench state, not project serialization. They start at origin with no directions selected. They persist while a new project is loaded; the geometry revision invalidates the numerical cache, but the old explicit route-orientation choice is reused against the new routes. Consider resetting the directions on project load so a prior project’s convention cannot silently carry over. This is a transient-state UX risk, not a sampler cache error.

Coordinate controls expose `TextInput` roles, axis-specific accessible names, SI-meter descriptions, and an accessible value. Their custom key editor supports digits, decimal/exponent/sign characters, Backspace, Delete, and Control/Platform+A; it appends characters and does not provide cursor positioning, selection, or paste handling. This is functional for replacement and end-appending but limited compared with a native text input.

The panel names its analytical scope in visible and accessible copy: selected report current treated as steady at the report endpoint, ideal zero-radius filament routes in vacuum, endpoint connectivity unvalidated, and no induction or transient Maxwell solution. This correctly limits the interpretation of the result.

## UI test coverage and remaining UX review

Feature-enabled TestPlatform coverage checks the panel and controls at 1000×700 and 1256×756, their containment in the Results viewport/window, pairwise non-overlap, coordinate editing, selected-report changes, cached value changes, Tab order, and arrow wrapping after directions have been selected. The test reveals the panel programmatically before interacting; native scrolling, platform screen-reader behavior, and the initial unselected radio state still need direct review. The accessibility-tree assertions run only when TestPlatform returns a tree. A native Wayland UX pass should check visible focus, scroll-to-control behavior, and spoken radio/value semantics.

## Validation on this review snapshot

| Command | Result |
|---|---|
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --quiet` | Passed: 341 tests |
| `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check` | Passed |
| `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` | Passed |
| `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support` | Passed |
| `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` | Passed |
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` | Failed: E0433 from the feature-gated shared test fixture |
| `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` | Failed: same E0433 |

This report describes the source before the follow-up fixes to the default test gate and initial radio interaction. Re-run the failed default commands and initial-state keyboard coverage after those fixes.
