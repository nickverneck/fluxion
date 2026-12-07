# Native Wayland critique: route endpoint distance refinement

**Result: incomplete; no UX approval.** The updated route copy and missing-anchor row were not reached in the native walkthrough. The Workbench client disappeared before the Properties inspector could be scrolled to the route endpoint section, and its exec session returned status 143 with empty stdout/stderr. I did not relaunch it.

## Build and environment

- Source commit: `2141032` (`Clarify route endpoint distance status`).
- Build: Rust 1.97.1, using the existing `/home/nick/dev/fluxion/target/workbench-ui` cache. The build completed successfully in 5.56 s.
- Binary SHA-256: see [`binary.sha256`](binary.sha256).
- Hyprland 0.57.2 on native Wayland (`WAYLAND_DISPLAY=wayland-1`). The mapped Workbench client reported `xwayland=false` at 1000×700.
- The 1000×700 disposable all-anchor fixture opened and Outbound selection worked. No Save action was used.

## What was and was not observed

The startup, fixture-open, and Outbound-selected screens are captured in this directory. The Workbench client was absent when the next pointer action attempted to reach the Properties scroll control. The final visible capture is [`outbound-scroll-down-8-1000x700.png`](outbound-scroll-down-8-1000x700.png); the route endpoint distance rows were below the visible inspector region.

Therefore this pass does **not** verify any endpoint distance value, the new “straight-line distance” copy, scope caveat discoverability, the “No saved terminal point” reason, the other three endpoint rows, or behavior at 1256×756. TestPlatform and source review remain the evidence for those behaviors. The UI was only observed through the upper Properties section; no overall usability conclusion is drawn from this incomplete pass.

AT-SPI lookup was attempted, but the Workbench PID was absent from the AT-SPI desktop tree. See [`atspi-check.txt`](atspi-check.txt). No spoken-output or live accessibility-tree claim is made.

## Exit and restoration

The application session for PID 322867 returned exit code 143 with no stdout or stderr; the termination cause is unknown. This was recorded in [`input-log.jsonl`](input-log.jsonl). I did not restart the application after it disappeared.

Before opening ElectroCAD, the desktop showed only Ghostty on workspace 1, cursor `(493,491)`, native Wayland, and the captured Hyprland config hash. After the client disappeared, the cursor was restored to `(493,491)`. Client list, active workspace/window, monitor, input devices, config-error output, cursor, and Hyprland config hash compare byte-for-byte with the baseline snapshots. The temporary wheel device was gone. See the `baseline-*`, `after-exit-*`, and `after-restoration-*` files.

## Suggested follow-up task

Repeat the route-separation native review at 1000×700 and 1256×756 after the cause of the Workbench exit is understood or the review launch can be kept alive through the walkthrough. Capture all four endpoint rows, scope-note visibility while the rows are on screen, and the attached-terminal/missing-anchor state. Keep P1 #8 open until this visual check passes.
