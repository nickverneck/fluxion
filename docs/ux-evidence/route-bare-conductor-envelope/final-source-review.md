# Bare-conductor route envelope final source review

**Date:** 2026-12-05  
**Reviewed source base:** `d4258c5` plus the uncommitted envelope implementation and fallback-copy correction.  
**Verdict:** Pass. The earlier medium fallback-copy finding is resolved. No new correctness, rendering, layout-test, or state-boundary blocker found.

## Findings checked

- The visible unrepresentable-envelope badge now says **“GEOMETRY NOT REPRESENTABLE AT THIS SCALE”**, which covers both f32 radial-resolution failures and corner-frame failures such as a 180° reversal cusp. The copy regression asserts the generalized wording. The existing accessible description already named both radius and corner geometry.
- The AWG diameter is retained in SI meters and divided by the shared route display extent in `f64` before checked conversion to the renderer's `f32`. Invalid/nonpositive values, conversion underflow/overflow, and offsets erased or distorted by vertex precision omit the envelope; no minimum-pixel thickness is substituted.
- The bounded eight-sided sweep closes both ends, transports frames along route corners, and falls back for unsupported cusp geometry. Capacity is checked before construction and is capped at 1,024 total segments / 65,536 vertices. Centerline routes remain available for picking, editing, measurement, and visible fallback.
- The separate triangle pass is depth-tested; its centerline guide pass is depth-independent and does not write depth. The renderer uses existing project geometry and wire configuration without mutating routes, design/model state, reports, energy ledger, selected sample, role selection, or camera fit.
- The ready and fallback badges expose scope/limitations. TestPlatform checks bounds, accessibility copy, overlay clearance, and state invariance at 1000×700 and 1256×756; these checks do not substitute for native GPU review.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml omitted_envelope_badges_explain_centerline_fallback`: **1 passed** after the copy correction.
- The implementation report records the full prototype and TestPlatform suites, strict all-target Clippy, `cargo check`, `cargo build`, and formatting check as passing before the copy-only correction. The correction agent reran focused copy/layout tests, formatting, and `git diff --check`.
- `git diff --check`: passed at review time.

The first source review remains preserved in `source-review.md`, including its low-priority recommendation to profile CPU mesh preparation before raising limits or expanding per-frame geometry. Native Wayland review remains the final check of actual GPU appearance, common-gauge visibility, and picking/layout in the live app.
