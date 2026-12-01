# Local route inspection final source review

## Result

Pass. The exact-crossing regression requested by the earlier source review is
now present. No source blocker was found. This report supersedes that review's
open crossing-test follow-up; the independent Wayland/UI review remains
outstanding.

## Findings

- `CameraState::inspect_route_point` selects the saved outbound or return
  display route by role and uses only the selected vertex's immediate adjacent
  vertices. The local radius is the maximum stable Euclidean neighbor
  distance. It does not use the other conductor's route when resolving a
  crossing. It validates the radius, f32 camera offset, and supported
  near-plane range before changing `target`, `fit_radius`, or `distance`.
- The added crossing fixture shares the exact normalized P2 coordinate between
  outbound and return routes, while the respective local radii are 0.1 and 1.0.
  It inspects both roles, checks that both cameras target the shared coordinate
  and use their own expected radius, then checks the project geometry remains
  equal to its clone.
- The adverse precision fixture has global extent 1, a selected normalized
  point `(0, 0.25, 0)`, and a distinct adjacent `1e-30` segment. The stable
  norm retains that segment, the f32 position precision guard rejects it, and
  the test checks both camera and project geometry are unchanged. A separate
  `4e-6` fixture covers the near-plane range rejection with unchanged camera
  state.
- The persistent notice is filtered by project revision, selected role, and
  saved point index. A changed route apply clears it; successful project
  replacement increments the revision and clears it. A successful inspection
  also clears it. The test covers persistence for the matching context and
  hiding after point, role, or revision changes.
- The action handler only reads saved geometry and updates camera/notice state;
  it has no path to design geometry, model, simulation state, or results. Point
  selection is accepted only when the draft role matches the currently
  selected routed role and its index exists in that role's saved route.
- Focus point still only changes the camera target. Local inspection changes
  the active fit radius and resets zoom while preserving orientation. Fit scene
  restores saved whole-project target/radius and zoom; Reset view reconstructs
  the project camera, restoring its default orientation. The framing regression
  covers both conductor roles, endpoint/interior points, two starting zooms,
  viewport sizes 1000x700 and 1256x756, geometry immutability, and full-route
  restoration.
- `implementation.md` is current: it records the crossing fixture, 1e-30
  precision guard, 199 passing tests, and the remaining native Wayland review.

## Validation run

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml viewport::tests::local_route_inspection_frames_saved_neighbors_and_fit_restores_whole_scene -- --nocapture` — passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml viewport::tests::local_route_camera_rejects_offsets_lost_to_f32_ulp_at_nonzero_targets -- --nocapture` — passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml project_file_tests::route_inspection_notice_is_persistent_for_its_exact_saved_point_context -- --nocapture` — passed.
- `git diff --check` — passed.

No GUI was launched as part of this source review.
