# GPUI scroll-wheel no-overflow follow-up

**Date:** 2026-12-04

**Scope:** Extend the TestPlatform routing regression to exercise the Design hierarchy's no-overflow wheel branch while keeping the normal Workbench layout unchanged.

## Measurements

The full Design hierarchy still overflows at 1256×1000: its maximum offset is 27.5 px, so a wheel event moves it to −27.5 px. The no-overflow branch is exercised at the next natural tall-window case, 1256×1100, where the Design max offset measures 0 px and a Design wheel event leaves its offset at 0 px. This run uses the normal four-role hierarchy and the normal Closed series loop summary.

| Window size | Design max offset | Design offset after wheel | Properties max offset | Properties offset after wheel |
| --- | ---: | ---: | ---: | ---: |
| 1256×1000 | 27.5 px | −27.5 px | 485 px | −52 px |
| 1256×1100 | 0 px | 0 px | 385 px | −52 px |

The no-overflow assertion allows at most 1 logical pixel of max-offset residue for GPUI layout rounding. It also checks the initial hierarchy offset is within that zero tolerance. The test dispatches a −64 px Design wheel at the scroll region and verifies the hierarchy offset remains exactly unchanged. It also verifies that Properties, camera, viewport wheel-listener count, selection, model configuration, project revision/name, Results visibility, result summary, and result status remain unchanged. Properties was measured to overflow at both heights, so the test verifies its normal wheel routing and does not treat it as a no-overflow case.

The original 1000×700 and 1256×756 overflow cases remain in the regression. TestPlatform reports wgpu `NoDevice`; the viewport-coordinate event reaches the viewport parent but its unavailable-device guard keeps the camera fixed. P2 #8 remains open for real mouse-wheel/trackpad validation.

## Validation

Focused regression passed at all four sizes (the 1000×700, 1256×756, 1256×1000, and 1256×1100 cases):

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support scroll_wheel_events_route_only_to_the_design_properties_or_viewport_target -- --nocapture
```

Full workbench suite passed (304 tests), strict Clippy passed, and the ordinary build completed:

```sh
cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support
cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings
cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml
cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml --check
git diff --check
```

Formatting and diff checks passed. No physical input was tested; parent P2 #8 remains open.
