# Manual-coordinate route measurement

## Scope

The route measurement target selector now cycles through **Same route**, **Other route**, and **XYZ coordinate**. Same-route measurements retain their chord and saved-route centerline distances. Cross-route measurements retain straight-line geometric separation without a route path. XYZ mode measures the selected saved route vertex to a user-entered target in SI metres.

The manual target is view-only and is not written into project geometry. Its result reports only overflow-checked 3D straight-line separation. The compact visible result keeps a zero-distance warning adjacent to the value; the accessible description retains full-precision coordinates and explains that the temporary point is not saved, and that zero distance does not imply physical contact or electrical connectivity. Manual coordinates are parsed as finite `f64` values and validated through `Point3::from_meters`; unrepresentable separation returns an error rather than an infinite result. Invalid drafts identify the failing axis and replace any previous result.

## Interaction and state

XYZ fields are conditionally rendered below the compact target-mode control. Activating the mode with Enter or Space focuses X; Tab advances X → Y → Z → Measure. Pointer activation focuses the corresponding coordinate field. The three fields remain in one non-overlapping row at the supported compact and wide window sizes.

Coordinate drafts and the active mode are view state. Changing a draft or mode clears the displayed result. The TestPlatform measurement path verifies that project revision and geometry, route selection and source point, camera, visible run ID, run counter/status, energy ledger, report count, and immutable plot data stay unchanged.

## Numerical and UI validation

- `3-4-12 → 13 m`: the selected route vertex is at the origin; the entered target is `(3, 4, 12) m`. This exact reference checks the f64 SI result. The manual geometry helper returns a scalar distance only, so no centerline path can be reported.
- Parser coverage rejects blank/malformed, `NaN`, positive/negative infinity, and decimal overflow drafts; signed and scientific finite values remain accepted.
- Overflow coverage verifies a finite saved point and finite entered point whose subtraction cannot be represented return `GeometryError::UnrepresentableDistance`.
- Result scoping checks mode and all three exact coordinate draft strings; changing any one hides the old measurement.
- TestPlatform interaction at 1000×700 and 1256×756 checks pointer and keyboard access, focus, Tab traversal, typed coordinates, exact 13 m output, invalid `1e309` feedback, old-result clearing, and unchanged project/simulation/energy state. The compact zero-distance follow-up also verifies that the value and adjacent contact/connectivity warning fit fully in the Properties scroll viewport at both sizes after the Measure action's reveal; it checks the complete accessible explanation and repeats project/simulation/energy invariants. Existing cross-route behavior is exercised after cycling back to that mode.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: **435 passed, 0 failed** (full suite after the compact-caveat fix).
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings`: passed.
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo fmt --all -- --check`: passed.
- `git diff --check`: passed.

## Review status and limitations

The initial implementation received an independent [source review](source-review.md). The first native Hyprland Wayland review verified the XYZ interactions and identified the compact zero-distance caveat clipping issue; its [report](wayland-review/report.md) and original captures remain unchanged as defect evidence. The compact fix is documented separately in [the follow-up implementation report](compact-caveat-fix-implementation.md), whose fresh [source review](compact-caveat-fix-source-review.md) approved the change. A native [fix retest](wayland-fix-review/report.md) confirmed both the zero-distance value and warning are visible together without scrolling at 1000×700 and 1256×756, with unchanged project/run/energy state; backlog P2 #67 is complete. TestPlatform establishes logical bounds and UI state; physical pointer behavior and spoken screen-reader output remain unverified. This feature measures point separation only and does not detect conductor surfaces, collision/contact, electrical connectivity, or a physical path to an arbitrary coordinate.
