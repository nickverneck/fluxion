# Bare-conductor badge/Fit scene source retest

**Date:** 2026-12-06  
**Reviewed source:** uncommitted route-envelope implementation and 420 px badge-width follow-up.  
**Verdict:** Initial source/TestPlatform layout fix passed; the optional Fit scene lookup found here was subsequently made fail-closed, independently reviewed, and confirmed by the native post-fix retest.

## Findings

- The initial native Wayland report measured the badge at `[257,111,448,48]` and Fit scene at `[693,111,70,29]`, a 12 px horizontal bounds overlap. The route badge now has a 420 px maximum width; with its observed native x origin this reduces the right edge to 677 px, leaving 16 px before Fit scene.
- The TestPlatform regression checks both 1000×700 and 1256×756. When the badge and Fit scene bounds share vertical space, it requires no intersection and at least 8 px clearance. Existing assertions still cover the camera-controls group, probe-status card, metric reference ruler, full accessible caveat/description, and unchanged project/model/run/ledger/sample/selection/camera state.
- The separate open P2 #37 task accurately records the native limitation: common AWG14 stays effectively one pixel even at local view, while AWG0 is visibly faceted. Its requirement keeps the main viewport true scale and calls for any future inset to state its display magnification and SI diameter.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support bare_conductor_envelope_badge_is_visible_accessible_and_view_only`: **1 passed**.
- `git diff --check`: passed during review.

## Follow-up

The earlier native capture shows the pre-fix overlap. A fresh native retest measured a 40 px gap at 1000×700 and a 16 px gap at 1256×756; the full badge remained visible, Fit activated, and viewport route selection worked. See the [post-fix native report and evidence](layout-wayland-retest/report.md); its 27-entry SHA256SUMS manifest was verified. The first regression used an optional Fit scene bound lookup. A follow-up changed it to `.expect("routed geometry exposes the Fit scene control")`; missing bounds now fail the test. The fresh [Fit Scene bounds regression review](fit-scene-test-review.md) confirms the fail-closed assertion.
