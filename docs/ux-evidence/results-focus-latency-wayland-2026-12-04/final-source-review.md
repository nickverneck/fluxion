# Results chart cache source review

## Verdict

No blocking source issue found for P2 #22 or P2 #23. Fresh native Wayland validation is still required before either backlog item is marked complete, especially the post-cache 700,000-report traversal check.

## Findings

- `ResultSnapshot` owns the lazy `OnceLock` plot cache through an `Arc`. A new snapshot receives a new cache scope; clones of the same immutable snapshot share it. The authoritative full `reports` vector is retained and remains the source for sample inspection and result metadata.
- The cached chart lines are built from the same report fields and labels previously used by `results_panel`. `PlotRange` is still calculated by `PlotRange::from_reports` over those same line values. The tests compare cached times, series values, and ranges against the retained reports.
- Each line's envelope-index cache is scoped to its immutable chart data and keyed by the exact plotted width bits. Same-width draws reuse the same `Arc`; a width change recomputes indices using the unchanged `chart_sample_indices` function. Tests compare both cache misses to direct results and cover resizing and returning to an earlier width.
- Cache synchronization uses a standard mutex around each line's last-width entry. The current canvas path reads or updates that entry on the UI draw path; the expensive computation occurs only on a miss. No UI/cache types enter the headless simulation crates.
- `format_axis_ticks` and `format_axis_range` share `AxisTickFormat`. Both the visible range header and accessible chart name call `format_axis_range`; expanded details continue to format the underlying padded endpoints at retained-value precision. The change does not alter `PlotRange`, report values, or envelope selection.
- The baseline latency report was captured with the pre-cache executable. The source shows that repeated full-history series, time-vector, range, and envelope work is now cached, but source inspection and unit tests do not establish the user-visible post-cache timing. The fresh Wayland critic must verify 300 ms traversal, visible and AT-SPI focus, cache behavior after resizing, and unchanged report state.

## Review scope

Reviewed the complete current source diff, backlog updates, both implementation reports, the baseline Wayland profile, and regression tests. This was a read-only review; no tests or GUI checks were run.
