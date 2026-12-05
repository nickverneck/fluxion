# Fresh native Wayland workbench task review — round 50

**Date:** 2026-12-05 (America/New_York)
**Result:** Opened a temporary routed project, selected both conductor roles, applied and restored one route coordinate, measured a route segment, and used Fit at 1000×700 and 1256×756. The measurement remained visible across resize. No new Workbench-owned defect was reproduced. The native GTK portal chooser's unusually large placement repeated at both sizes; this is recorded as a portal/compositor environment observation because this review could not attribute or control its bounds from ElectroCAD.
**Run/Results limit:** I inspected the available run controls and empty result state, but did not start a simulation or exercise populated Results. See the [round 45 full Results walkthrough](../fresh-workbench-ux-critic-round45/report.md) for the existing one-hour Results coverage.

## Environment and build

- Repository revision at launch: `2db700f5adee742fa645a8b12fd7187a25f74545`.
- Workbench binary: `target/workbench-ui/debug/electrocad-workbench-prototype`; SHA-256 `b72d6a4486d93e79d056fcb7811251e2b7cebc29796143adcbc28e1c1cd8905a`.
- Built with Cargo 1.97.1 from `prototypes/workbench-ui/Cargo.toml`.
- Hyprland 0.57.2, Wayland native (`xwayland=false`), workspace 1, HDMI-A-1 at 3840×2160, 30 Hz, scale 1.
- Workbench window was placed at `(100,100)` and tested at 1256×756 and 1000×700.
- AT-SPI and GNOME toolkit accessibility were temporarily enabled to inspect names, roles, bounds, and activation. The screen reader remained disabled. Input was compositor-injected or invoked through AT-SPI; no physical pointer, keyboard, or spoken screen-reader output was tested.

The pre-review desktop had one Ghostty client on workspace 1 at `(22,22)`, size `3796×2116`, and cursor `(600,265)`. Before and after snapshots, settings, and cursor state are included here.

## Walkthrough

I launched the built prototype in its built-in 48 V demo at 1256×756. I opened the GTK **Open File** chooser, entered `/tmp/electrocad-round50-route.json` in its location field, and opened the generated temporary V3 project. The fixture has 3 m outbound and return centerline routes:

- Outbound: `(0,0,0) → (0,0,2) → (1,0,2)` m.
- Return: `(0,0.05,0) → (0,0.05,2) → (1,0.05,2)` m.

The temporary fixture SHA-256 is `bb31d8031ddebbe3e304bc30cc9fdc0157080182c71062e36a821d357442ab45`. The copied fixture and generator are retained as evidence. The GTK chooser added the temporary path to the session's recent-files list; after the review I removed only that exact entry and deleted the temporary file.

I selected **Outbound wire** in the Design hierarchy, opened Point controls, navigated to P2, and changed its X coordinate from `0` to `0.1` m. Applying the coordinate changed the derived route length from `3.00 m` to `2.90 m` and showed **UNSAVED CHANGES**. I then restored X to `0`, applied again, and confirmed the route returned to `3.00 m` and the project status returned to **SAVED PROJECT**. This was an in-memory edit to the temporary fixture only; I did not save it.

From Outbound P2 I measured to P3. At both sizes the read-only result was a `1 m` 3D chord and `1 m` centerline path. After resizing from 1256×756 to 1000×700, the full measurement remained visible without another Measure action. It stayed visible when resized back. I used Fit at both sizes and returned to the full route viewport. I also selected **Return wire**, confirmed its P2 coordinates `(0,0.05,2)` m and 3.00 m route length, then selected Outbound again.

The simulation controls showed **Run 1 hour**, **Run Until**, and **Single Step** enabled; Pause, Resume, and Cancel unavailable. The result-metrics panel said results were unavailable until a report sample exists and displayed dashes. There was no populated Results view in this no-run state. I did not run a simulation, save the project, or change an on-disk project.

## Native chooser observation

The GTK portal Open File window was a separate native Wayland client (`xdg-desktop-portal-gtk`) at `(0,0)`, size `1891×2116`, while the Workbench was at both 1256×756 and 1000×700. It covered the Workbench and nearly the monitor height, with the remaining desktop visible on the right. The portal geometry was identical at both Workbench sizes. The picker showed unrelated `.3mf` files in Recent as well as JSON files; Open filtering is already an open backlog item and is not duplicated here.

This is repeatable in the tested session, but the visible client is owned by `xdg-desktop-portal-gtk`, and this pass did not establish that ElectroCAD can set its size or position. I therefore record it as a platform/portal observation, not a new ElectroCAD backlog task. Canceling with Escape returned to the Workbench. See [the 1256×756 chooser capture](open-dialog-full.png), [the 1000×700 chooser capture](open-dialog-1000-full.png), and their client snapshots.

## Outcomes and evidence

- **No new actionable Workbench defect reproduced.** Route selection, coordinate Apply and restore, 3D chord/path measurement, resize retention, and Fit behaved as expected at the tested sizes.
- **No simulation or Results walkthrough was performed in this session.** The run controls and empty metrics state were only inspected. The prior [round 45 review](../fresh-workbench-ux-critic-round45/report.md) contains the full Results walkthrough.
- [Opened routed project at 1256×756](route-open-1256x756.png), [selected Outbound](outbound-selected-1256x756.png), [coordinate edit applied](coordinate-applied-1256x756.png), [coordinate restored](coordinate-restored-1256x756.png), and [Return selected](return-selected-1256x756.png).
- [P2→P3 measurement at 1256×756](measure-p2-p3-1256x756.png), [measurement after resize to 1000×700](resize-1000x700.png), [Fit at 1000×700](fit-1000x700.png), and [final viewport at 1256×756](final-viewport-1256x756.png).
- `task-log.jsonl` records inspected accessibility nodes, actions, bounds, screenshots, and window state. `input-log.txt` records injected text and pointer/keyboard events. `*-tree-*.json` files preserve the accessible trees.
- `sha256-manifest.txt` contains SHA-256 hashes for every other file in this evidence directory.

## Cleanup and preservation

I closed only the Workbench process started for this review. The temporary route edit was restored to the fixture baseline before closing; the fixture was never saved and no simulation was run. The temporary `/tmp` project and its GTK Recent entry were removed. After cleanup, Hyprland again showed only the original Ghostty client on workspace 1 at `(22,22)`, size `3796×2116`; HDMI-A-1 remained at scale 1; the cursor returned to `(600,265)`. `toolkit-accessibility=false`, `screen-reader-enabled=false`, and AT-SPI `IsEnabled=false` match the recorded initial state.
