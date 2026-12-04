# Route point controls discoverability implementation

## Change

The existing pinned action beside the saved-route card displays the compact label **Point controls**. Its accessible name identifies the route role (`Show <role> route point controls`), and its description explains that it reveals and focuses the one-based Point number field and names Previous/Next. The companion action displays **Inspect**. Both remain in their existing Tab positions; no second focus stop or pinned coordinate editor was added.

Activating Point controls focuses Point number and scrolls the Properties panel to one group containing the Point-number label, field, Go, Previous, and Next. Go also leaves focus on Point number and reveals the full group after selected-context reflow. Previous/Next retain focus on the activated button and reveal the same group. The action changes only inspector view/focus state.

The Go reveal uses bounds recorded by the controls group's prepaint callback. That callback runs after the scroll container applied the current frame's offset, so when the fresh bounds change the offset it requests another animation frame. This ensures the new offset is painted without waiting for unrelated user input.

## Automated coverage

GPUI TestPlatform regressions exercise 1000×700 and 1256×756. They check the action's accessible name/description and single accessible entry, focus, painted Point-number label/field/Go/Previous/Next bounds, P1→P2, the disabled Next boundary at P70, wrapped P36/P65 navigation, and direct Go P36→P65. The Go case clicks the painted button and checks the group after one draw. Tests compare project revision and geometry, camera, visible run ID, run counter/status, energy ledger, report count, and completed plot-data identity across navigation.

The route-point Tab-index assertion verifies the pinned action occupies the same single sequential stop. Existing route focus-target coverage exercises point navigation stops and wire boundaries. TestPlatform also verifies non-overlapping action-button bounds; native Wayland evidence checks that the visible label glyphs do not collide.

## Validation

- Focused Show point controls and wrapped-context tests — passed at 1000×700 and 1256×756.
- Focused route-editor reachability test — passed at both sizes, including Point-number focus after Go and explicit X-focus/reveal coverage.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — passed, 308 tests.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `git diff --check` — passed.
- Fresh native Wayland retest on rebuilt source — passed at both requested sizes; direct P36→P65 showed all controls after 450 ms without further input. See [redraw-fix retest](redraw-fix-native-retest.md).

## Limits

The long route is a layout fixture intended to make the saved coordinates and adjacent segment labels wrap; it is not a physical geometry recommendation. Native review used synthetic input on Hyprland at scale 1 and did not cover a screen reader, physical input, other compositors, or high-DPI scaling. The coordinate editor is not pinned; users can reach it by scrolling Properties or explicitly focusing/revealing its field.
