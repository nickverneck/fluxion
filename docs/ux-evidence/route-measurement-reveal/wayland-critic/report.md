# Native Wayland retest — route measurement reveal

Date: 2026-12-05 (America/New_York)  
Reviewed source: worktree based on `4c22d7e`, including the pending result-bounds fix described in the parent [implementation note](../implementation.md).  
Environment: Hyprland 0.57.2; native Wayland (`xwayland=false`); HDMI-A-1 at 3840×2160, 30 Hz, scale 1; NVIDIA RTX 3080. Input was compositor-injected. The Workbench was floated at `(100,100)`.

## Procedure and results

Opened the saved fixture [`70-point-outbound-route.json`](../../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json) through the Workbench Path field. It remained marked **Saved**. No edits were applied, no project was saved, and no simulation was run. The viewport showed the saved outbound centerline, and the hierarchy/inspector showed Outbound P1/70 selected.

At **1000×700**, entered target `70` and clicked **Measure** at global `(1045,398)` (client-local `(945,298)`). The initial target-field click missed: screenshot `08` still shows `1`. After correcting the field coordinates, the input log records `7` and `0`; screenshot `09` shows an intermediate redraw with `7`. The after-click capture shows target `70` and the P1→P70 result, confirming the measured target, but a settled target-70 pre-click frame was not captured. After the deferred reveal settled, with no Properties scrolling after the click, the complete result heading, chord distance (`≈17.2638 m`), and centerline path distance (`≈17.934 m`) were visible together inside Properties. See [missed-coordinate frame](live/08-target-p70-1000x700.png), [intermediate target-entry frame](live/09-target-p70-1000x700.png), and [result after click](live/10-measurement-after-click-1000x700.png).

At **1256×756**, the Properties panel initially retained its previous scroll offset after resize. I returned it to the top with 127 synthetic Up-control presses; the last pre-action frame shows the top content (`Measure`, route length, then model parameters) and a disabled Up control. I then clicked **Measure** once at global `(1297,360)` (client-local `(1197,260)`) and captured after the reveal settled, without scrolling afterward. The full heading and both distance rows fit inside the same Properties viewport. See [Properties at the top before click](live/16-properties-top-1256x756.png) and [result after click](live/17-measurement-after-click-1256x756.png). The earlier resize frame [11](live/11-resized-after-measurement-1256x756.png) is setup evidence only: it preserves the previous scroll offset and is not the acceptance capture.

## State checks

For 1000×700, the pre/post regions covering the project/hierarchy and viewport (`785×480` from client origin) and the simulation strip (`1000×212` from y=488) each had **0 changed pixels**. For 1256×756, the project/hierarchy/viewport region (`960×480` from client origin) and the simulation region (`1256×213` from y=543) each had **0 changed pixels**. Thus the visible route/camera/selection and run state were unchanged; the simulation status remained `Project opened · next run starts at t = 0 s` with no result values.

Client snapshots confirm the native Wayland app ID, client position, and requested size. The 1000×700 startup snapshot predates fixture Open and therefore has the built-in-project title; the post-Open snapshot has the fixture title. The 1256×756 before/after snapshots retain the fixture title. The P1/70 Outbound context stayed visible after measurement. The app does not appear in the live AT-SPI application tree in this environment, so native focus was not independently read through AT-SPI; the TestPlatform regression covers retained Measure focus.

## Cleanup and scope

The Workbench was closed without saving. Cleanup snapshots show workspace 1 active, only the original Ghostty client, the cursor restored to `(970,1080)`, and the monitor still at 3840×2160@30 Hz and scale 1. Screenshots 01–07 are setup. Screenshot 08 records a missed-coordinate attempt where the target remained `1`; screenshot 09 is an intermediate `7` redraw, not a settled pre-click target capture. Screenshot 10 is the 1000×700 result acceptance capture, with target `70` and the complete P1→P70 result. Screenshots 11–15 are intermediate resize/scroll-reset states; screenshots 16/17 are the 1256×756 pre/post acceptance pair.

This validates only the visible inspector reveal workflow. It does not validate physical mouse input, high-DPI scales, screen-reader focus, route measurement physics, or simulation correctness. The `pixel-checks.txt` file records the crop comparisons and their zero-difference results; the parent `sha256-manifest.txt` covers this evidence and the implementation note except itself. The Round 44 source UX critique remains in its own separately hashed archive.
