# GPUI draw phase diagnostics source review

**Date:** 2026-12-07
**Scope:** Independent read-only review of the uncommitted draw-phase and view-self-time diagnostic changes in `prototypes/workbench-ui/src/main.rs` and `prototypes/workbench-ui/README.md`.

## Result

**Pass. No blocking source defect found.** The diagnostic uses the pinned GPUI 1.25.203 foreground journal APIs correctly, keeps the additional work behind the existing debug-plus-feature gate, reports bounded phase samples and journal gaps, and does not modify project, camera, selection, or simulation state.

## Review evidence

- `gpui::profiler::journal::ForegroundJournal::collector()` starts an independent cursor at the journal's current offered sequence. The implementation creates it during the first diagnostic render, before that in-progress draw is journaled, then drains once on the stopping render. This captures the completed draws from the same bounded interval as the frame histogram baseline/delta. The pinned GPUI source documents this collector behavior at `bite-gp-authoring-1.25.203/src/profiler/journal.rs:1274-1288, 1315-1343`.
- `ForegroundEvent::Draw(FrameTiming)` exposes `DrawPhases::{request_layout, prepaint, paint}`. The implementation derives all three per-frame samples from those fields. Nearest-rank p50/p95 indexing is correct for the bounded 1–240 sample range, and empty phases are explicitly reported as `n/a`.
- `ForegroundEvent::View(ViewTiming)` exposes a static view name, phase, and GPUI-computed self duration. The implementation aggregates by `(name, phase)`, orders rows by cumulative self time with deterministic key tie-breaking, limits output to eight rows, and labels GPUI's 500 µs reporting floor. It does not sum inclusive parent and child timings.
- The foreground journal is app-thread scoped and its `Draw` entries carry a `window_id`, while `ViewTiming` entries do not. The current Workbench opens one app window, so the summary scope is appropriate for this capture. If additional GPUI windows are added, frame events should be filtered by the Workbench window and view attribution will need an explicit window-scoped strategy.
- The collector reports dropped/unavailable entries. `DrainedEntries::lost` is the aggregate count, and the implementation preserves it while consuming discontinuity entries. Captures with a nonzero `gpui_journal_entries_lost` must be treated as incomplete.
- The phase-sample vector is limited to 240 entries and reports overflow; journal storage itself is a fixed-size GPUI ring. The only diagnostic calls occur in the feature-gated frame-pacing path. Default builds do not compile this code.
- The README accurately distinguishes CPU draw phases and view self time from compositor presentation, delivered FPS, and GPU execution. It also explains the view timing floor and that ordinary element-building helpers are not separate views.

## Validation and limits

The implementation author reported these passing checks: formatting, `git diff --check`, default `cargo +1.97.1 check`, 349 feature-enabled tests, and feature-enabled strict Clippy with `-D warnings`. I did not rerun builds or tests and did not launch the GUI. A native Wayland capture is still required to obtain attribution numbers and check that the report is readable in the running application; these source checks do not identify a performance bottleneck by themselves.
