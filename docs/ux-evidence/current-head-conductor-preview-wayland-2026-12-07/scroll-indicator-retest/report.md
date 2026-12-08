# Results scroll indicator native Wayland retest

**Verdict: failed; P3 #56 remains open.** The first real keyboard activation of Field crashes the Workbench before the preview, position indicator, or Up control can be checked. This is a blocker in the current refresh implementation.

## Environment and setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), scale 1, workspace 2.
- Built and launched the current Workbench with `./prototypes/workbench-ui/run.sh`; client PID 667980.
- At 1256×756, ran the read-only demo to completion: report 3600/3600 at 3600 s. No project was saved.
- Temporarily enabled toolkit accessibility and `org.a11y.Status.IsEnabled` for the AT-SPI bridge. `screen-reader-enabled` stayed false.
- The initial Results state reported `Results scroll position: top` and `Scroll Results upward, unavailable`. One Tab from the selected Results tab focused **Show local conductor field preview**; the focused button and initial state are recorded in the snapshots.

## Failure

After focusing Field, I sent a real evdev `KEY_ENTER` event with `/tmp/electrocad-uxinput.py key KEY_ENTER`. The Workbench process exited before a post-activation snapshot could be taken. Its panic was:

```text
thread 'main' panicked at /home/nick/.cargo/registry/src/index.crates.io-*/bite-gp-authoring-1.25.203/src/window.rs:6042:31:
this method can only be called during request_layout, prepaint, or paint
```

The guard at that dependency line is `Window::current_view()`'s `debug_assert_paint_or_prepaint()`. `Window::request_animation_frame()` calls `current_view()`; the current callback at [main.rs:8591](../../../../prototypes/workbench-ui/src/main.rs:8591) invokes `request_animation_frame()` from `on_next_frame`, outside paint/prepaint. The native event therefore demonstrates a runtime panic before any synchronized state can be assessed.

The successful one-hour run, Results top state, and focused Field state are preserved in [`completed-1256.json`](completed-1256.json), [`results-top-1256.json`](results-top-1256.json), and [`field-focused-1256.json`](field-focused-1256.json). [`field-focused-before-enter-1256.png`](field-focused-before-enter-1256.png) was captured after a Hyprland shortcut attempt that did not activate Field; it is explicitly not a post-Enter image. There is no post-Enter or one-second snapshot because the application had exited.

## Coverage limits

This run does **not** pass P3 #56. Space, AT-SPI Click, pointer activation, the 1000×700 size, post-activation role focus, immediate/idle chip and Up state, all six metrics and caveat after activation, state-invariance comparison, and idle redraw behavior could not be checked after the panic. The existing 1256×756 completion snapshot retains the pre-activation run state and eight ledger rows, but there is no after-activation snapshot to compare against.

## Cleanup

The crashed Workbench process was absent. No project was saved. Workspace 2 and cursor `(353,295)` were preserved. Toolkit accessibility and AT-SPI `IsEnabled` were returned to false; the screen-reader preference remained false. [`before.json`](before.json) and [`after.json`](after.json) record the matching environment and Hyprland configuration hash.

## Evidence

- [Completed one-hour run](completed-1256.png)
- [Results top](results-top-1256.png)
- [Field focused before actual Enter](field-focused-before-enter-1256.png)
- [AT-SPI snapshots and event log](input-log.jsonl)
- [Before/after desktop and accessibility state](before.json), [after.json](after.json)

