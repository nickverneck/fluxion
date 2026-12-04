# Independent source review: pinned Results sample navigation

**Date:** 2026-12-04
**Scope:** Uncommitted changes in `prototypes/workbench-ui/src/main.rs` and the implementation report. Source review only; no implementation edits.

## Result

**Blockers: none found.** The source matches the reported layout and navigation behavior. Sample selection updates only the selected report index and closes its exact-value disclosure; it does not modify the retained result or cumulative ledger. Boundary transitions redirect focus to the still-enabled neighboring control when the activated control owns focus.

## Checks

- The navigation row is a fixed sibling between the scroll hint and `results-scroll-content`. Charts, sample values, ledger, and tolerance remain inside the scroll container. The row has a named `Group` role and a polite live setting; each navigation control has a `Button` role, a specific accessible name, a description, and an unavailable state at boundaries.
- Explicit tab indices place Results, Previous, Next, the three chart summaries, chart disclosures, and the sample exact-value disclosure in the stated order. The disabled boundary control is removed from sequential focus while remaining represented in the accessibility tree. The former focus handlers that scrolled the Results content when sample controls received focus are removed.
- The focus recovery helper checks that the activated control owns focus before moving focus. It transfers focus from Previous to Next at the first sample and from Next to Previous at the last sample. One-sample and stale-index behavior is covered by the related unit tests.
- The layout regression checks row bounds at top, middle, and bottom scroll offsets at 1000×700 and 1256×756; checks separation from Results and camera controls; checks the sample disclosure remains after chart disclosures; and checks the selected sample and cumulative ledger values.

## Validation run

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support retained_sample_navigation_stays_pinned_at_compact_and_wide_sizes -- --nocapture` — passed (1 test, both sizes).
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support results_accessibility_tests -- --nocapture` — passed (26 tests).

## Review note

The pinned-layout regression does not simulate sequential Tab traversal or dispatch a real AccessKit action. Its activation path programmatically focuses a handle and then sends a pointer click; that verifies pointer activation and offset preservation, but does not itself model keyboard or accessibility activation despite the test comment. The explicit indices, focus registration, focus-recovery implementation, and existing transition tests support the intended behavior by inspection. Native AccessKit/AT-SPI behavior remains for the separate Wayland review already noted in `implementation.md`.

## Addendum

The GPUI test comment was corrected during integration to describe programmatic focus followed by a TestPlatform click. That clarifies the pointer-activation coverage; sequential Tab traversal and actual AT-SPI action dispatch are still not simulated.
