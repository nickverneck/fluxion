# Independent source review — magnetic probe direction inference

**Date:** 2026-12-07

**Reviewed revision:** `2b47c01aee9c2dbaa19ced8afcdf11bbfe6803cf` (`Profile Shockley transient clone cost`) plus the uncommitted inference changes present at review time.

**Result:** No source-level blocker found. Field-sampler equivalence and live reset/replacement interaction remain validation gaps for the implementation owner to close.

## Scope and conclusion

I reviewed the electromagnetic inference API, its Workbench adapter and state handling, the magnetic probe controls, and the analytical magnetics/backlog updates. The inference contract is bounded to the fixed battery/passive-load discharge model. It uses the declared terminal map and stored endpoint labels; it does not inspect route geometry, proximity, component ordering, or IDs as an electrical sign convention.

For each route, the implementation requires one battery terminal and one load terminal. A complete accepted set assigns all four route endpoints and all four terminals once, puts BatteryPositive and BatteryNegative on different routes, and therefore leaves one load terminal on each route. Positive discharge current goes from the BatteryPositive endpoint to that route's load endpoint, and from the other route's load endpoint to BatteryNegative. Start-to-End flow maps to `AlongVertices`; End-to-Start maps to `AgainstVertices`. This matches the documented conventional-current sign rule.

The project adapter maps the saved outbound/return component IDs and battery/load terminal component IDs to small electromagnetics descriptors. Unknown IDs and component/terminal mismatches return unavailable. The headless electromagnetics crate has no project or UI dependency. Manual selections are kept as per-route overrides; effective directions use override-first precedence, the reset handler clears both overrides only when inference is available, project replacement clears overrides, and the preview cache key includes effective directions.

The new UI copy describes directions as inferred from declared attachments and clarifies that the attachments do not establish physical contact. The code provides an accessible button, keyboard activation, an accessible name/description, and an explicit tab index. Source inspection did not establish a blocker in those paths, but they still need runtime interaction review.

## Validation run

Commands run from `/home/nick/dev/fluxion`:

- `git diff --check` — passed.
- `cargo test -p electrocad-electromagnetics` — 39 passed, 0 failed.
- `cargo clippy -p electrocad-electromagnetics --all-targets -- -D warnings` — passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml project_magnetic_probe_direction_inference_tests -- --nocapture` — 5 passed, 0 failed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml` — 348 passed, 0 failed.

The focused UI tests cover custom project IDs, arbitrary attachment order, both endpoint orientations, unknown route/terminal IDs, invalid component/terminal pairs, incomplete and unsupported topologies, and per-route manual override precedence. The electromagnetics test enumerates all 24 terminal assignments, accepts the 16 assignments that place one battery terminal on each route, and permutes each attachment list through all 24 orders; it also covers missing, extra, and duplicate attachments and both battery terminals or both load terminals on one route.

## Remaining validation

- No focused regression yet compares the field sampler using inferred directions with the same sampler given equivalent explicit directions. The API's direction tests and the existing independent finite-segment field references test adjacent pieces, but do not prove that end-to-end equivalence.
- No runtime TestPlatform interaction yet invokes the new “Use inferred directions” action, verifies its focus/reveal behavior, or checks a project replacement containing complete attachments while manual overrides are present. The pre-existing replacement regression checks that overrides clear for a project with no attachments, which does not cover the new inferred default.
- The new reset action has not yet received a fresh native Wayland walkthrough at 1000×700 and 1256×756. No live layout, keyboard, or AT-SPI finding is claimed here.

These are validation gaps, not observed source blockers. No implementation files were changed during this review.
