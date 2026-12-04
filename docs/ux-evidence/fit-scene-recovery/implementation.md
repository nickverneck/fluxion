# Fit scene Workbench button regression

**Date:** 2026-12-04
**Scope:** Verify the rendered Workbench `Fit scene` button after local route inspection and zoom, at 1000×700 and 1256×756.

## Test flow

For each window size, the GPUI TestPlatform regression creates a 70-point routed project, serializes it with the current project writer, and opens that temporary saved file through `Workbench::open_project_file`. The project is loaded with its saved baseline and route geometry. The test retains a deterministic completed result, selects the outbound route, and loads saved point P36 into the route inspector draft.

The initial whole-route camera state is computed from the loaded geometry. The test locally inspects P36, applies zoom, and confirms that camera state differs from the whole-route fit. It then obtains the painted `fit-camera` bounds and dispatches a pointer click at their center, exercising the actual button handler. After settling the UI, the camera state exactly equals the whole-route camera state.

The before/after snapshots also assert that Fit preserves project revision/name/path, saved-versus-dirty state, route geometry, simulation configuration, selected hierarchy role, selected route draft, visible run ID, run status, Results visibility, energy ledger, report count, and the identity of retained plot data. The temporary JSON file uses an RAII cleanup guard.

The test uses the current canonical V3 project serializer with persisted routed geometry; it does not write or migrate a legacy V2-schema file. The separate live Wayland review can use the existing saved [70-point routed project fixture](../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json).

## Validation

Focused test passed at both sizes. Full workbench validation passed (306 tests):

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support
cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings
cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml
cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml --check
git diff --check
```

TestPlatform has no usable wgpu device; this verifies button dispatch and the resulting camera model state, not the rendered view.

## Native Wayland review

A fresh native critic opened the saved 70-point route, locally inspected P35, and activated the actual Fit scene control at both sizes. The full route returned to view; P35 stayed selected, and the completed 3 s result remained visible. No project design input was edited or saved. See the [Wayland critic report, event log, and screenshots](wayland-critic.md).

This was Hyprland virtual-pointer input on a 1× RTX 3080 display, not physical pointer hardware or a high-DPI check. Parent P1 #4 remains open for the broader renderer release review.
