# Saved terminal-anchor route measurement source review

## Verdict

Approved. I found no source-level blocker in the saved-terminal measurement implementation.

## Review findings

- The calculation resolves only an existing `TerminalLocation` by the selected semantic terminal ID, then delegates to the existing route-vertex-to-`Point3` helper and checked `Point3::distance_to`. It does not use route attachments, derive a missing endpoint from a route, or construct contact/connectivity semantics (`prototypes/workbench-ui/src/main.rs`, `measure_saved_route_vertex_to_terminal_anchor` around line 6018 and `measure_selected_route_to_target` around line 11019).
- The returned distance is typed as SI `Meters`, and geometry errors, including an unrepresentable f64 distance, become an unavailable result. Saved terminal targets carry no centerline path. Result copy and the accessible description identify point-to-point separation and disclaim contact/electrical connectivity.
- Measurement feedback is scoped by project revision, source role/point, mode and target inputs, plus the selected terminal ID and saved `Point3`. Selector cycling clears the notice immediately; changing an anchor's saved coordinate also fails the visibility context comparison (`route_measurement_notice_for_target` around line 5843 and `cycle_route_measurement_terminal_target` around line 10978).
- An empty terminal list has a dedicated unavailable result and accessible status. The target-mode control skips the missing selector and returns focus to Measure; same-route, other-route, and XYZ modes remain available.
- The selector uses only persisted locations and their order. Its accessible name/value identify the current terminal, its description includes the stored SI coordinate and point-only caveat, and pointer, Space/Enter, Tab, and Enter-to-Measure behavior are covered by TestPlatform.
- Tests include the independent 3–4–12 m → 13 m reference, missing-anchor resolution, opposite near-maximum finite coordinates yielding a typed overflow error, stale-result scoping by terminal ID and coordinate, and compact/wide UI state invariance. The implementation report records 440 feature-enabled tests passing plus strict Clippy, all-target check/build, format, and diff checks. I reviewed those reports; this source review did not rerun the suite.

## Remaining verification

Native Wayland pointer, keyboard focus, and rendered compact/wide result visibility remain for the separate UI/UX critic. This is a review handoff, not a source blocker.
