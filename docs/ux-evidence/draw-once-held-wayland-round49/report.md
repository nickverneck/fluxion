# Held `draw-once` viewport error banner — native Wayland review

**Date:** 2026-12-05
**Reviewer:** fresh native UX critic
**Scope:** Verify the held draw-error banner and synthetic pointer click at exact 1000×700 and 1256×756 client sizes, then confirm the one-shot error expires and the viewport draws again.

## Environment and preservation

Hyprland 0.57.2, native Wayland (`xwayland=false`), `WAYLAND_DISPLAY=wayland-1`, HDMI-A-1 at 3840×2160 logical output and scale 1. The debug binary was `target/workbench-ui/debug/electrocad-workbench-prototype`, SHA-256 recorded in [`binary-sha256.txt`](binary-sha256.txt). Each trial used a fresh process with `ELECTROCAD_VIEWPORT_FAULT=draw-once` and `ELECTROCAD_VIEWPORT_FAULT_HOLD_MS=10000`.

The initial desktop had only Ghostty PID 1019 on workspace 1. Each test workbench was floated at logical origin `(100,100)`, resized to the target client size, and closed after recovery. Before/after Hyprland client and active-workspace snapshots match: the Ghostty client remained at the same address, position, size, and workspace, and workspace 1 remained active. No project was saved and no simulation was run.

Both injected-failure diagnostics name **894×577 px** as the first-render size. During the held state, Hyprland confirmed exact client sizes of 1000×700 and 1256×756, and the screenshots show the banner at those sizes. This verifies banner/input layout at the target window sizes; the error diagnostic does not report either target size.

## Results

| Client size | Held banner and click | Recovery |
|---|---|---|
| 1000×700 | Banner visible. A synthetic left click at client-local `(500,165)` landed inside it at T+1.84 s. No recovery was logged before capture; Battery remained selected. Before/after screenshots are pixel-identical (0 changed pixels). | `recovered after a successful draw` logged at T+10.66 s. The settled capture shows the circuit scene, with no error banner. |
| 1256×756 | Banner visible. The same client-local click landed inside it at T+1.84 s. No recovery was logged before capture; Battery remained selected. Before/after screenshots are pixel-identical (0 changed pixels). | Recovery logged at T+10.64 s. The immediate capture shows the rendered circuit scene with the error banner still present; after 1.5 s the settled capture shows the scene without the banner. |

The immediate 1256×756 state suggests the banner can remain visible briefly after the first successful draw, even though the scene is already rendered. It cleared in the settled capture. This is a short-lived overlay update delay, not a missing scene recovery in this run.

## Evidence

- 1000×700: [held before click](1000x700-held-before-click.png) · [held after click](1000x700-held-after-click.png) · [recovered immediate](1000x700-recovered-immediate.png) · [recovered settled](1000x700-recovered-settled.png)
- 1256×756: [held before click](1256x756-held-before-click.png) · [held after click](1256x756-held-after-click.png) · [recovered immediate](1256x756-recovered-immediate.png) · [recovered settled](1256x756-recovered-settled.png)
- Per-trial timing and compositor operations: [1000×700 input log](1000x700-input-log.txt) · [1256×756 input log](1256x756-input-log.txt)
- Application output: [1000×700 app log](1000x700-app.log) · [1256×756 app log](1256x756-app.log)
- Initial/final desktop state: [`environment-before.txt`](environment-before.txt), [`clients-before.json`](clients-before.json), [`clients-after.json`](clients-after.json), [`active-workspace-before.json`](active-workspace-before.json), [`active-workspace-after.json`](active-workspace-after.json)
- SHA-256 values for the report and evidence files: [`sha256-manifest.txt`](sha256-manifest.txt)

## Limits

Input was injected through Hyprland Lua, not physical mouse hardware. With the viewport unavailable, the test can say Battery stayed selected and the full application screenshot did not change; it cannot establish camera or canvas-picking behavior underneath the banner. The injected failure is an application-level one-shot draw error, not GPU device loss. The test does not establish behavior at fractional scale, other window sizes, or under concurrent simulation.
