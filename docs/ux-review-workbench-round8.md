# Workbench UX review — round 8

## Scope and environment

This review exercised the committed run-control and bounded-chart implementation in the GPUI/wgpu workbench prototype. It checked a one-hour run, Run Until, Single Step, Pause, Resume, cancellation, and SOC cutoff, then inspected full-history charts at 1000×700 and 1256×756.

No desktop display was inherited (`DISPLAY` and `WAYLAND_DISPLAY` were unset; `XDG_SESSION_TYPE=tty`). A native X server could not be started: `Xorg.wrap` reported that only console users may start X, and direct `/usr/lib/Xorg` startup failed because `/dev/tty0` was not accessible. No Wayland compositor executable was installed. I used Xvfb without a window manager, which does not validate native decorations, compositor behavior, GPU pacing, or Wayland.

The prototype was built and run with:

```sh
DISPLAY=:92 RUST_MIN_STACK=16777216 CARGO_BUILD_JOBS=1 ./prototypes/workbench-ui/run.sh
```

The first cold compile hit a Rust 1.97.1 LLVM SIGSEGV; retrying with one build job and a 16 MiB Rust thread stack completed. After rebuilding the prototype against the updated simulation clock helper, the UI cutoff case passed. Mesa reported that Xvfb could not provide DRI3, so these observations use its software/offscreen path rather than the native GPU path.

The Xlib window-tree probe reported the app window as exactly 1000×700 and, on a second Xvfb server, exactly 1256×756. The server had no window manager or decorations; the latter is therefore the captured app surface size, not a managed desktop-client measurement.

## Observed behavior

- At 1000×700, **Run 1 hour** completed at 3600.000 s with 3600 reports. The plots showed the entire 1–3600 s history, numeric value ranges, and distinct outbound/return temperature legend strokes. The header explicitly said that the min/max envelope is drawn from actual samples and that all reports are retained.
- **Single Step** after target completion advanced exactly one second: the final sample became 3601.000 s, report count 3601, and status read “Single step complete”. Editing the target to 3610 and using **Run Until** completed at 3610.000 s with 3610 reports.
- A rapid **Run 1 hour → Pause** sequence paused cleanly at 0.000 s before its first report and showed the stored 3600 s resume target. **Resume** then completed the same run at 3600 s. This checks the pause-before-first-step edge; it did not measure a mid-run pause latency.
- Changing the target to 100000 s, starting **Run Until**, and immediately pressing **Cancel** stopped at 6017.000 s with 6017 reports. The result snapshot and graphs remained available, and status said the session was discarded.
- From a fresh run, **Run Until 100000 s** stopped at the localized SOC cutoff: 34344.32257497555 s, 34345 reports, and SOC 0.050000. The result header identified the cutoff and the status reported the same event. Current, voltage, and wire-temperature plots were present, spanned the full reported time range, and retained their extrema. At 1000×700 the energy ledger starts below the plots and the result view advertises scrolling for ledger/tolerance details.
- After resizing that cutoff result to 1256×756, the graph cards remained legible, the x range still covered the full history (endpoint label abbreviated to `3.4e4`), the temperature traces remained distinguishable, and the result header retained the exact cutoff time and 34345-report count.
- At 1256×756, the screenshot showed the workbench through the fidelity banner, followed by an empty lower area of roughly 184 px where the simulation section and controls should appear. The same empty area appeared on a fresh app window at this size; at 1000×700 the controls were visible and clickable. This reproduction used an unmanaged Xvfb surface and needs confirmation on a normal X11 session before it is treated as a desktop regression.
- The hierarchy exposes a useful `Tab · ↑/↓ · Enter/Space` hint. Simulation controls have readable labels and source-defined focus-visible styles, but the empty lower area at 1256×756 prevented interaction testing there. Screen-reader and accessibility-tree behavior were not tested.

## Follow-up tasks

1. **Verify larger-window control layout on managed X11.** Repeat at a real 1256×756 client size. If the 184 px simulation area is still blank, fix the vertical flex/overflow layout so the run controls, status, and summary remain visible and operable. Current evidence is limited to Xvfb without a window manager.
2. **Review the compact results viewport.** At 1000×700 the ledger is below the plot cards and requires scrolling. Check that users can discover and reach the ledger and tolerance controls without losing the time-series context.
3. **Complete native interaction review.** Check visible keyboard focus, mid-run Pause/Resume responsiveness, and the larger-window control layout in managed X11; then repeat on Wayland and a high-DPI display when an appropriate session is available.

## Evidence

- `/tmp/electrocad-cutoff-fresh-1000x700.png` — fresh-build cutoff, 1000×700 app window.
- `/tmp/electrocad-cutoff-fresh-1256x756-wait.png` — same cutoff result resized to 1256×756; charts remain, simulation bar is blank.
- `/tmp/electrocad-pause-attempt.png` — pause before the first sample.
- `/tmp/electrocad-resume-attempt.png` — resumed 3600 s run.
- `/tmp/electrocad-cancel-attempt.png` — canceled run retains its 6017-report snapshot.
- `/tmp/electrocad-run-until-3610-result.png` — absolute target completion at 3610 s.

