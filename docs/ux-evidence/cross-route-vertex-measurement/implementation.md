# Cross-route saved-vertex measurement

## Scope

The selected saved point on the Outbound or Return conductor can now be measured to a one-based saved point on either route. The target route control starts on the selected source route and switches to the other route. The same-route calculation retains both its 3D chord distance and centerline path distance. A cross-route calculation reports only 3D straight-line separation; the application does not invent a path between conductors.

The calculation reads authoritative `Point3` values in SI meters and uses the existing overflow-checked `Point3::distance_to` operation. The Workbench does not edit project geometry or simulation inputs. The result explicitly says that geometric distance, including zero distance, does not establish physical contact or electrical connectivity. Changing the target route or target-number draft clears the prior result. Result visibility is also keyed to the project revision, source role/point, target role, and target input.

This extends saved route-vertex measurement only. It does not add free-space picking, component poses, terminal surfaces, solid conductors, or electrical contact modeling; the larger P1 #8 geometry task remains open.

## Validation

- `cross_route_measurement_reports_only_si_chord_and_rejects_missing_or_invalid_geometry` checks a synthetic 3–4–5 m cross-route separation, confirms the path result is absent, retains a same-route path reference, and rejects missing project geometry and an out-of-range target index. It also checks the full-precision accessible SI description and contact/connectivity caveat. Coordinates and references are exact integer meter values, so exact `f64` equality is appropriate for these fixtures.
- `cross_route_measurement_is_reachable_and_read_only_at_compact_and_wide_sizes` exercises pointer, Space, and Enter activation at 1000×700 and 1256×756. It confirms the 1 m Outbound P1 to Return P1 result, target-route invalidation, absence of a cross-route path metric, and preservation of project revision/geometry, selected source, camera, run identity/status, report count, energy ledger, and plot data.
- `route_measurement_status_persists_only_for_its_saved_source_context` now also checks target-role and target-input invalidation.
- `route_inspector_visibility_layout_tests`: 18 passed, including compact and wide scroll/visibility regressions and route midpoint insertion/removal.
- `result_and_inspector_tab_stops_are_unique_and_sequential_through_conductor_controls`: passed after adding the selector to the ordered tab sequence.
- Full Workbench TestPlatform suite: 430 passed, 0 failed.

The target-route selector is integrated into the existing measurement heading row to preserve the compact inspector's vertical budget. The independent source review approved the SI distance path, stale-result scoping, caveats, and state invariants; see [source review](source-review.md). Native Hyprland Wayland review at 1000×700 and 1256×756 passed pointer and AT-SPI switching, visible focus, Tab traversal, fit, same-route/cross-route result semantics, and project/run/ledger invariance; see the [native review](wayland-review/report.md). Enter/Space activation could not be established through the available native input-injection tools, while TestPlatform covers both keys. Physical keyboard input and spoken screen-reader output remain unverified.
