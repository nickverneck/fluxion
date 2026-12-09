# Save As cancellation status — implementation and independent review

**Baseline revision:** `0355fc052f470dceb02b6dc0c413436e64afc65b`<br>
**Reviewed source SHA-256:** `4198926537732239f15ad99f2412e3e8410040cf67c8f51b72396cdbcbff7419`<br>
**Status:** Independent source review and native Wayland retest passed.

## Change reviewed

`request_save_project_as` now clears the retained Open-canceled flag after its guards pass and immediately before opening the Save As picker. The project-panel feedback path promotes only the exact “Save As canceled · current project unchanged” notice above the generic dirty reminder, so it remains exposed to visual and accessibility clients while the separate project-state label still says “UNSAVED CHANGES.”

The sequential TestPlatform regression seeds a saved path and baseline, makes the design dirty, observes the original Open-canceled feedback, then cancels Save As. It verifies the latest visible and accessible message, retained dirty state and UNSAVED CHANGES label, unchanged path/saved path/name/model configuration/geometry/run status/Results visibility, and renderer-equivalent path matching.

## Independent review

A fresh source-review agent inspected the action guards, feedback precedence, and regression. Its first pass found that a dirty design's generic reminder still outranked the notice. The fix was narrowed to the exact Save As-cancellation notice; a further review found that the regression needed to model a dirty *saved* project. The final review at the exact source hash above approved the scoped precedence change and the strengthened fixture with no blockers. Other notices and Open-canceled precedence remain unchanged.

## Automated validation

The coordinator reran the final focused sequential regression with `gpui-test-support`: **1 passed**. Pinned Rust 1.97.1 formatting for both the prototype and root workspace, root formatting, and `git diff --check` passed. Strict Clippy for the production binary passed. Strict all-target Clippy did not pass: it reported 11 test-only `clone_on_copy`/`needless_borrow` lints in unchanged viewport-chart tests around `main.rs:36835–37299`, outside this change. The implementation agent also reported the 2 focused `project_panel` tests passed. The initial focused invocation omitted `gpui-test-support` and ran zero tests; subsequent feature-enabled invocations ran the intended regression.

### Clippy follow-up

A later behavior-neutral cleanup in the test-only viewport/chart module removed those 11 lints. Fresh source review approved it at source SHA `0267e14296c63684474ab6a99daa6040a1eb9ed3572074cbeae9988a65fdd01c`; strict all-target Clippy with `gpui-test-support`, pinned formatting, and `git diff --check` now pass. No production code changed. The lint cleanup did not rerun the simulation regression or build because disk space was constrained.

## Remaining validation

The fresh native Wayland retest passed at 1000×700 and 1256×756 with a dirty saved project. Both sizes showed Open-canceled feedback followed by the full Save As-canceled status in AT-SPI. The dirty design and saved path, hierarchy, 3,600 reports, selected sample, chart descriptions, completion state, and eight ledger entries stayed unchanged; the temporary baseline SHA stayed fixed and its directory was removed. The visible compact status is ellipsized while AT-SPI contains its full text. The native pass used compositor-injected Escape and AT-SPI, not physical input; Orca speech remains unverified. See the [Wayland retest report and checksums](wayland-critic/report.md).
