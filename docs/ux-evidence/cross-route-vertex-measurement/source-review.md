# Cross-route saved-vertex measurement source review

## Review scope

Reviewed the uncommitted cross-route saved-vertex measurement implementation and its focused tests in `prototypes/workbench-ui/src/main.rs`, plus the implementation and validation summary in `docs/ux-evidence/cross-route-vertex-measurement/implementation.md` and the bounded P1 #8 backlog entry in `docs/backlog.md`.

## Findings

**Approved; no blocking source issue found.**

- `measure_saved_route_vertices` reads the saved source and target `Point3` values and delegates 3D distance to `Point3::distance_to`, retaining finite-range/error checks. Same-route measurements still return chord and centerline path distances; cross-route measurements return only the chord distance (`Option::None` for path distance). See `main.rs:5812–5850`.
- Measurement notices are scoped to project revision, source role and point, target role, and exact target input (`main.rs:5737–5761`). Changing the target selector or editing the target-number draft clears the notice (`main.rs:10748–10760`). Project replacement and saved route edits also clear it.
- The cross-route visible result and full-precision accessible description call the value a geometric straight-line separation and state that it does not establish contact or electrical connectivity, including when the displayed distance is zero (`main.rs:22645–22729`, `main.rs:22786–22789`). The control description distinguishes same-route path distance from cross-route separation (`main.rs:19509–19549`, `main.rs:19550–19570`).
- The calculation path only reads geometry and publishes a view notice; it does not edit the project or simulation. The TestPlatform interaction regression checks project revision and geometry, source selection and point, camera, run ID/status, report count, ledger, and plot-data identity before and after measurement at 1000×700 and 1256×756 (`main.rs:31947–32130`).
- The focused helper coverage checks exact SI cross-route distance, absence of a fabricated path, same-route chord/path retention, missing project geometry, out-of-range targets, and clear user-facing role wording (`main.rs:15867–15959`). Result scoping and sequential focus-stop tests cover target changes and the added selector (`main.rs:16008–16085`, `main.rs:28191–28218`).

## Limits

This was a source review; it did not independently launch the Workbench or inspect the native Wayland/AT-SPI tree. The separate native UI critic should verify the selector, result presentation, focus, and accessible names at the supported window sizes. The feature remains limited to saved route vertices and does not model free-space picks, component poses, conductor solids, physical contact, or connectivity.
