# Local route inspection source review

## Review result

The corrected implementation passes the source and numerical review. The
camera action is view-only, resolves the selected point from saved route data,
and rejects local scales that the f32 camera cannot represent before changing
camera state. The Wayland/UI critic review remains separate.

## Source findings

- The selected route index is accepted only when the route-point draft belongs
  to the currently selected conductor and the index exists in that conductor's
  saved geometry. Draft coordinate text is not used. Battery/load roles and
  invalid indices leave the camera unchanged.
- The local framing radius is the largest stable Euclidean distance from the
  saved point to its immediate previous/next point. The scaled distance helper
  preserves small representable f32 differences that a direct squared norm
  would underflow. The sphere-fit distance is
  `radius / sin(limiting half-FOV) * 1.12`, so the adjacent points fit with the
  12% camera margin. Yaw/pitch are preserved; zoom resets to 1 relative to the
  local fit.
- `Fit scene` restores the saved whole-project target/radius and resets zoom
  while preserving orientation. `Reset view` constructs a new project camera,
  restoring the default orientation as well. Pan motion scales with the local
  to global fit-radius ratio.
- The near plane is clamped to `[1e-6, 0.05]`. The action first rejects a local
  camera offset that could round away at the normalized target's f32 precision,
  then rejects radii whose near plane would be below `1e-6` at minimum zoom.
  The 1e-30 m regression fixture remains distinct after shared f32
  normalization, measures with the scaled norm, and returns an error without
  changing camera state or saved geometry. The 4e-6 fixture reaches the
  separate near-plane range rejection. The ordinary whole-scene camera keeps
  its 0.05 near plane; the far plane remains 100. Route normalization bounds
  each axis span to one display unit, and the narrowest supported fit aspect is
  0.05, keeping adjacent local endpoints inside the far plane.
- Tests iterate both conductor roles and each endpoint/interior point at two
  starting zooms and two viewport sizes. They verify target, orientation,
  radius, neighbor projection within a 2% edge margin, geometry immutability,
  and restoration of the full route by Fit scene. An exact crossing between
  outbound and return routes remains role-specific because indexing and radius
  calculation use the selected route. An adjacent duplicate vertex is rejected
  by the shared route-display conversion before camera mutation and produces a
  visible inspection error. There is no dedicated exact-crossing regression
  test yet.
- The UI stores only camera state and a point-scoped diagnostic; the action
  does not write design geometry, simulation state, or result snapshots. The
  diagnostic is keyed by project revision, role, and point index, is hidden
  when that context changes, and is cleared after successful geometry apply or
  project replacement.
- The pinned Properties context stays outside the scrollable editor. The action
  has a tracked focus handle, visible focus style, tab index after the command
  palette field, button role, role/point-specific accessible name, and a
  description explaining view-only behavior and Fit scene restoration. Its
  error feedback is a polite live status scoped to the same saved point.
  GPUI's focused clickable-element behavior supplies Enter/Space activation;
  the local handler explicitly manages Tab and Shift+Tab.

## Validation run

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml viewport::tests::local_route -- --nocapture` — 4 passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml` — 199 passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.

## Follow-up

Add an explicit test where outbound and return vertices coincide but their
adjacent segment lengths differ, and verify inspecting each role centers the
same location while using that role's own neighbors. The behavior follows from
the current role-specific indexing path, but the crossing case is not directly
locked by a regression test. Update `implementation.md` to report the corrected
199-test count and the new small-scale camera guard before committing.
