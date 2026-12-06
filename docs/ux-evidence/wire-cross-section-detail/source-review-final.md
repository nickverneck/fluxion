# Independent source review: selected-wire cross-section detail

## Result

No blocking source findings. The review covered the final implementation against the true-scale route viewport, SI diameter and target-plane scale calculations, unavailable and unrepresentable-value handling, GPUI accessibility/layout semantics, view-state invariants, and the added tests.

## Findings

- The detail derives nominal SI diameter from the selected wire's AWG configuration and uses the same `CameraState::metric_reference_scale` as the viewport overlay. The implementation does not alter the physical 3D route.
- Invalid AWG/scale/apparent-size inputs do not produce a fabricated factor. The source-review finding that an overflowing factor was incorrectly described as a missing viewport scale was corrected: the final presentation identifies an unrepresentable magnification separately and has a regression assertion.
- The detail is a read-only, nonfocusable 2D group, identifies the nominal solid-round bare-metal assumption, and retains the route centerline as the pick/measurement guide.
- Moving metric-scale calculation to `Workbench::render` to share it with the detail is behaviorally equivalent to the prior viewport calculation. It also deliberately avoids stale canvas bounds when Results replaces the viewport.
- The compact visible heading abbreviates “reference” as `ref.`. The independent reviewer asked the native review to confirm the target-plane cue is understandable at both sizes; see the Wayland critique.

## Scope

This review is source-level only. It does not establish native Wayland legibility, spoken screen-reader behavior, physical-model validation, GPU performance, or high-DPI behavior. Native UX observations are recorded separately in `wayland-critic/report.md`.
