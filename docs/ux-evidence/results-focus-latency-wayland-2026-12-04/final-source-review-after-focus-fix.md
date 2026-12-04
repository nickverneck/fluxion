# Independent source review: Results chart cache and focus fix

**Review date:** 2026-12-04

**Reviewer:** fresh source review agent

**Scope:** uncommitted chart-data/sample cache, padded range formatting, and color-only Results chart focus refinement.

## Disposition

No source-level blockers found. The cache is scoped to an immutable `ResultSnapshot`, keeps the original report history as the authoritative data, and reuses sample indices only when the exact canvas width is unchanged. The range summary and accessible chart name use the same formatter as the visible axis ticks. The focus refinement changes border color without adding a border-width override.

P2 #22 remains open pending native Wayland verification. The source change cannot establish that the visible focus ring now paints within 300 ms, and the suspected focus-width/cache-miss cause was not measured in the earlier run.

## Findings

- `ResultPlotData` is lazily created in the result's `OnceLock`; a new `ResultSnapshot` initializes a new lock. Its time and plotted-value arrays are copied from the same frozen report vector, and each `PlotRange` is computed from the same values as before. No mutation path for a completed snapshot's reports was found.
- The sample-index cache is per plotted line and per result. Its only varying input is canvas width; `times`, `values`, and `range` are immutable for that cache's lifetime. Width is keyed by exact `f32::to_bits()`, and a changed width replaces the one retained entry. Cache hits return the same `Arc` allocation. `None` gap markers and min/max-envelope indices are retained exactly.
- Existing envelope selection remains the source of truth. The new cache tests compare against `chart_sample_indices`, check same-width reuse, check resize recomputation, compare plotted values and ranges to reports, and check cache scope replacement. Existing envelope tests continue to cover endpoints, extrema, and gaps.
- `format_axis_range` asks `axis_tick_format` to select precision from the same three tick values produced for the visible two-interval Y axis. It applies that precision to summary endpoints and the chart accessible name; full-precision details and report/sample values are unchanged. Added cases cover the reported temperature range, compact values, negative values, and scientific notation.
- `results_chart_focus_style` refines border color only. Its regression test verifies that the refinement equals the color-only style and adds no border-width override. The live focus-ring result remains an empirical question for the next Wayland critic.

## Limitations

- The cache adds six `f64` arrays alongside retained reports (time plus five plotted series), and keeps one sample-index allocation per plotted line and last-used width. This trades memory for avoiding repeated full-history extraction and envelope scans. The change does not benchmark that memory cost.
- The draw path discards the returned cache-hit boolean, so it provides no runtime hit/miss diagnostic. The prior critic did not record canvas width or cache recomputation timing; therefore the width-invalidation explanation remains a hypothesis.
- I did not run the GUI or tests during this read-only review. The implementation report records 294 passing workbench tests, strict Clippy, build, formatting, and diff-check results; those results were not independently reproduced here.

## Source references

- `prototypes/workbench-ui/src/main.rs`: `ResultSnapshot`, `ResultPlotData`, `PlotLineSampleCache`, `format_axis_range`, `results_chart_focus_style`, and `plot_panel`.
- [Implementation and validation report](implementation.md)
- [Post-cache native Wayland critique](../chart-cache-wayland-2026-12-04/critic-report.md)
