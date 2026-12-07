# Viewport CPU capture source review

## Result

**Pass for a native Wayland capture.** The fixed-scene viewport recorder is
bounded, opt-in, separated from the normal pointer-gesture recorder, and
reports CPU method timings without presenting them as GPU or compositor
measurements. This is a source review only; I did not run the app or tests.

## Findings

- The fixed-scene capture path is compiled only with both `debug_assertions`
  and `frame-pacing-profiler`. Its environment parser accepts only `1` or
  `true`; the launch wrapper enables the Cargo feature for that diagnostic
  launch. Without that path, the existing debug pointer-gesture recorder
  remains available through its separate environment variable.
- `Viewport::new` reads the environment once and creates the fixed-scene
  recorder already collecting. The Workbench's final diagnostic render takes
  its summary before writing either report. The viewport recorder stops when
  it drains a partial batch or after a complete batch, so samples are not
  extended by the final render. An absent viewport or empty capture produces
  an explicit `viewport_cpu_summary=unavailable` line.
- Storage is preallocated for 60 samples and collection stops at 60. Failed
  `Viewport::draw` calls are included in fixed-scene call and failure counts
  with total method time; phase metrics are only present if execution reached
  those phases. A failed call clears the preceding draw start, so later
  intervals do not bridge across it. A final short batch is labeled partial.
- Successful fixed-scene batches buffer the formatted summary, and partial
  batches format only when the Workbench drains them. Stderr writes occur in
  `advance_frame_pacing_diagnostics`, after the captured viewport calls. The
  60th-call formatting still happens in the recorder's drop path, but it does
  not perform I/O and is excluded from the saved draw-total duration.
- The output labels the interval as draw-entry rather than presentation and
  every duration group as CPU wall time rather than GPU duration. Queue submit
  and `paint_texture` are measured as CPU call durations. No GPU timestamp or
  presentation measurement is implied.
- Pointer-gesture collection remains gesture-scoped. It still counts only
  successful draws, clears its interval anchor after a failed draw, and starts
  the next successful sequence without an interval spanning that failure.
  Existing gesture tests continue to exercise these cases; new feature-gated
  tests cover the explicit environment gate, buffered 60-sample completion,
  and partial output with a failed call.

## Non-blocking precision note

The recorder's `Instant` is created in the first debug-only statement inside
`Viewport::draw`, after looking up/filtering the optional recorder. It
therefore begins immediately after method entry, rather than before every
instruction in the method. This excludes the earlier `gpu_canvas` callback as
documented; the only additional excluded work is that recorder lookup. For
strict wording, describe the total as starting at the beginning of the draw
body after the diagnostic lookup, rather than at the exact method entry.

## Documentation follow-up

The new README and backlog entries correctly state the scope boundary and CPU
versus GPU distinction. At review time, the release-gap audit still said
feature tests were pending, although the implementation run had already passed
the feature-enabled test suite. Update that status when recording the capture
results. Native Wayland behavior and the resulting measurements still require
the planned live capture and separate UI critique.
