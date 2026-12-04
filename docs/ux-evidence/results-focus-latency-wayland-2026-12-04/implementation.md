# Large-history Results redraw cache

## Change

Each completed `ResultSnapshot` now owns a lazy, immutable chart-data cache. It retains one shared time vector, the current/voltage/temperature series, and each chart's padded range. The original `ResultSnapshot.reports` vector stays intact for exact sample inspection and report export.

Each plotted line also owns a bounded sample-index cache keyed by its plot width. Repainting at the same width reuses the exact indices returned by `chart_sample_indices`; a width change recomputes the envelope for the new width. A replacement result gets a new `OnceLock`, so data from one run cannot leak into another. The renderer still maps cached actual-report indices into screen coordinates for each paint.

The canvas paint path calls `PlotLineSampleCache::indices_for` on every draw. Its hit result and tests show that focus-only redraws at unchanged dimensions reuse the same index allocation. The full report samples and existing first/min/max/last envelope behavior are unchanged.

## Validation

- Focused tests verify cached times, series values, and `PlotRange` exactly match the retained reports.
- Cache tests compare cached indices with the uncached min/max-envelope function, verify same-width hit and shared allocation, and verify resize invalidation/recomputation.
- Result replacement gets a new cache scope.
- A style regression test verifies that chart focus only changes border color and does not override the base border width.
- Workbench tests: 294 passed, 0 failed.
- Strict all-target Clippy with `-D warnings`: passed.
- Workbench build: passed.
- Formatting and `git diff --check`: passed.

## Wayland check and focus-ring follow-up

The baseline profile found focus events at 329–659 ms and about one CPU core of work during an isolated delayed focus update. After adding the chart cache, a fresh native Wayland critic completed a 700,000-report run and got the expected AT-SPI focus state for all nine rapid 300 ms transitions, with callbacks at 202.9–251.3 ms. The visible cyan ring did not follow that state within the same 300 ms captures: the screenshots still showed focus on Results, and the isolated first chart-focus callback arrived at 336.65 ms. The ring was visible after one second. This improves on the uncached 658.8 ms callback but does not meet the visible-focus acceptance criterion. See the [post-cache critic report](../chart-cache-wayland-2026-12-04/critic-report.md).

Source inspection found a likely additional full-history cache miss: the chart's normal border is 1 px while its focused style changed it to 2 px, and sample indices are keyed by exact canvas width. The Wayland run did not log the focused canvas width or cache miss, so this remains a hypothesis. The focus style now changes only border color and keeps the base 1 px border geometry stable; a regression test checks that the focus refinement does not add a border-width override. A fresh native Wayland critic must verify the rebuilt binary with rapid 300 ms transitions, both visible pixels and AT-SPI state, and a settled visible ring. P2 #22 remains open until that live check passes.
