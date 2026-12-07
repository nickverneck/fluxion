# GPUI prepaint attribution source review

**Result:** Pass for the temporary profiler-gated measurement. This was a
read-only review of the detached worktree's copied GPUI source, Workbench hook,
patch artifact, and report; I did not run the GUI or edit application source.

## Findings

- `root_compute_layout` brackets outermost `Window::compute_layout` calls
  observed during the main root's `prepaint_as_root` pass. Nested calls remain
  inside the outer interval instead of being added twice. The timer includes
  GPUI wrapper/context work plus the layout engine call and measure callbacks;
  it is correctly named as method CPU time rather than pure Taffy node time.
- The main root call is timed as one interval. Its residual subtracts the
  outermost compute intervals and is explicitly labeled bounds plus recursive
  prepaint. The documentation correctly retains root bounds resolution,
  descendant lazy bounds, recursive hooks, and rebuilt-view work outside those
  measured intervals. The surrounding remainder subtracts the complete root
  call from whole-window prepaint; it includes root stretching and later
  inspector/deferred/prompt/drag/tooltip/hit-test work. These categories are
  disjoint by construction. `checked_sub` marks inconsistent samples
  unavailable instead of saturating or hiding an accounting error.
- The opt-in environment parser is read once and only enabled in debug builds
  with GPUI's `profiler` feature. The release path returns false. The Workbench
  collector retains at most 60 valid attribution samples, reports dropped and
  unavailable counts, and drains one formatted summary after the fixed-scene
  capture. I found no per-frame diagnostic I/O.
- The sample summary pairs all three components with whole-window prepaint on
  the same 60 events. The report notes that all-event phase means can differ
  because they retain more events. Labels distinguish CPU wall time from GPU
  execution and compositor presentation.
- The temporary patch is confined to a copied `bite-gp-authoring 1.25.203`
  crate and disposable worktree. The main checkout's GPUI dependency and
  product source remain unchanged. Feature-off checks, feature-enabled checks,
  release feature checks, 352 feature-enabled tests, formatting, and app
  Clippy are reported as passing; the pinned dependency's unused-import
  warning is identified as pre-existing.

## Interpretation boundary

The measurement supports that `Window::compute_layout` is the dominant
instrumented CPU cost in this fixed-scene root-prepaint workload. It does not
allocate that method duration to individual Taffy nodes, identify which
measure callback or subtree dominates, or establish GPU execution/presentation
time. The proposed next diagnostic should refine layout-compute contributors
before any layout optimization is selected.

The report's controls show differences of opposite sign across the two client
sizes and correctly avoid claiming a causal timer-overhead estimate. The
reported 40-file checksum manifest also passes when checked from the evidence
directory.

Source reviewed: the patch in
`docs/ux-evidence/gpui-prepaint-attribution-wayland/temporary-source.patch`,
`Window::layout_roots` and `Window::compute_layout`, profiler `DrawPhases`, and
the app's bounded `GpuiJournalDiagnostics` collector/formatter in the retained
detached worktree.
