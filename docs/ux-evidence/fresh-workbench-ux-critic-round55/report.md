# Fresh Workbench UX review — round 55

## Outcome

Reviewed the current Workbench at **1000×700** and **1256×756** on native Hyprland/Wayland. I found **no new actionable UI/UX defect** and propose no new backlog item. The project, run, selected sample, energy ledger, and camera behaved consistently through the reviewed flows.

This was a UI workflow check, not a validation of the underlying physics. No project was saved. The loaded all-anchor project is a disposable fixture copied into this evidence folder.

## Build and test setup

- Revision: `c8401c8063e2d60bef64559de8fcc628cd8a58da`.
- Built with `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml` and launched `prototypes/workbench-ui/target/debug/electrocad-workbench-prototype` (PID 764230, `xwayland=false`). Source and executable hashes are in [source-binary-sha256.txt](source-binary-sha256.txt).
- Desktop at review start: Hyprland 0.57.2, HDMI-A-1 at 3840×2160, scale 1. Baseline workspace was 2 and the Workbench was placed on workspace 3 for review. At cleanup, Hyprland had switched to a 1920×1080 `FALLBACK` headless output; all DRM connectors reported `disconnected`. I left monitor configuration untouched. See [start state](monitors-before.json), [cleanup state](monitors-after.json), and [connector status](display-connectors-after.txt).
- All input was synthetic: AT-SPI actions, Hyprland-injected pointer events and `send_shortcut` keys. I did not use physical mouse/keyboard input or verify spoken screen-reader output.
- An initial attempt accidentally launched the old binary at `target/workbench-ui/debug/electrocad-workbench-prototype`. Those screenshots showed the older three-mode description and are isolated under [stale-prebuilt-binary](stale-prebuilt-binary/); they are **not** findings from the current head.

## Workflows exercised

### Project, hierarchy, and geometry — 1000×700

Opened [fixture-all-anchors-v5.json](fixture-all-anchors-v5.json), selected Outbound in Design, and exposed the Properties route controls. Four pointer activations advanced the target selector through Other route, XYZ coordinate, Saved terminal (Battery positive), and Same route; the current description names all four modes. The selector’s [cycle snapshots](current-head-cycle-1-1000x700.json)–[4](current-head-cycle-4-1000x700.json) and [route properties snapshot](current-head-route-properties-1000x700.json) record the controls and state.

The saved-anchor measurement from Outbound P1 `(0, 0, 0) m` to Battery positive `(0.12, 0.05, 0) m` reported `0.1300000000000000 m`. One focused synthetic Space advanced Battery positive to Battery negative exactly once and kept focus on the selector. Evidence: [measurement result](saved-terminal-measure-positive-1000x700.json), [selector before Space](saved-terminal-space-before-1000x700.json), [after Space](saved-terminal-space-after-1000x700.json), and [anchor control](saved-terminal-battery-positive-1000x700.png).

### Design, Library, material, camera, and route-point navigation — 1256×756

Design ↔ Library retained the selected Outbound context. Tab from Library advanced through component cards and auto-scrolled to Copper and Aluminum material detail controls ([first Library focus](library-first-tab-1256x756.png), [tab sequence](library-tab-step-1-1256x756.json)–[6](library-tab-step-6-1256x756.json)). In the inspector, Copper → Aluminum → Copper updated the selected material radio and returned to the fixture’s Copper setting ([selected Aluminum](material-aluminum-selected-1256x756.json), [Copper restored](material-copper-restored-1256x756.json)).

The viewport’s Focus P1 and Fit scene controls changed the camera view; Fit restored the full scene. Opening the camera controls exposed six axis-side views ([before](camera-before-focus-1256x756.png), [focused](camera-focused-p1-1256x756.png), [restored](camera-fit-restored-1256x756.png), [axis controls](camera-view-controls-1256x756.json)). Next and Previous moved the selected route-point summary P1 → P2 → P1; P2 showed its saved coordinate `(0, 0, 2) m` ([P2](route-point-next-confirmed-1256x756.json), [return](route-point-return-1256x756.json)).

At 1256×756, all four measurement modes also cycled once each ([mode snapshots](wide-mode-cycle-1-1256x756.json)–[4](wide-mode-cycle-4-1256x756.json)). Same-route P1→P1 reported zero chord and centerline length; cross-route P1→P1 reported `0.050000000000000003 m`, explicitly labeled geometric separation without implying contact or connectivity ([same route](current-same-route-measure-1256x756.json), [other route](current-other-route-measure-1256x756.json)). The saved-terminal measurement again returned `0.1300000000000000 m` ([1256 result](saved-terminal-measure-positive-1256x756.json)). One focused Space advanced Battery positive → Battery negative exactly once ([before](saved-terminal-space-before-1256x756.json), [after](saved-terminal-space-after-1256x756.json)).

### Simulation and Results — 1256×756

Single Step advanced from the initial state to `t = 1.000 s` and paused ([snapshot](single-step-1256x756.json)). Run 1 hour completed at `t = 3600 s` with 3,600 retained reports. The final dashboard showed 1.991 A, 47.841 V, 90.05% SOC, 25.33 °C for each wire, and an energy residual of `8.961194453149801e−9 J` ([Results view](one-hour-results-top-1256x756.png), [state and ledger metadata](after-one-hour-run-start.json)).

Previous/Next navigated sample 3600 → 3599 → 3600. Selecting sample 3599 did not change the cumulative ledger, which remained explicitly scoped to `t = 3600 s`, or the final-value dashboard ([previous](results-previous-sample-1256x756.json), [next](results-next-sample-1256x756.json)). The Ledger button exposed the cumulative ledger and its signed boundary descriptions ([ledger view](ledger-visible-1256x756.png)).

The tolerance form requires both absolute and relative inputs: leaving the relative field blank produced `INVALID`; `1e−6 J` absolute plus `1e−12` relative produced `WITHIN TOLERANCE` for the one-hour residual ([invalid state](tolerance-assessed-1256x756.json), [pass state](tolerance-assessed-pass-1256x756.json)). After a 7200 s run, the residual was `2.0857328308920842e−8 J`; setting `1e−8 J` absolute and zero relative produced `EXCEEDED TOLERANCE`, then I restored `1e−6 J` and `1e−12` and reapplied for `WITHIN TOLERANCE` ([7200 s residual/tolerance](tolerance-fail-7200-1256x756.json), [final state](final-ui-state-1256x756.json)).

Run Until paused at `t = 7088 s` toward 7200 s; Resume completed at 7200 s ([paused](pause-active-run-until-7200-1256x756.json), [resumed](resumed-run-complete-7200-1256x756.json)). A further long Run Until accepted focused Space on Pause and paused at `t = 8464 s` toward 1,000,000 s ([active controls](active-run-before-space-pause-1256x756.json), [after Space](active-run-space-pause-fast-1256x756.json)). These checks confirm the controls can stop and resume the worker independently of the viewport.

## Findings and backlog proposal

No new issue reproduced on the manifest-built current-head binary. No new backlog item is proposed. The initial stale-binary captures were retained solely for traceability and must not be used to infer current behavior.

## Restoration and artifacts

The UI test made no project-file changes or saves. The final tolerance inputs were restored to a passing setting. Full current-head interaction events are in [current-head-input-log.jsonl](current-head-input-log.jsonl); baseline compositor, monitor, cursor, accessibility, and source metadata are retained alongside this report. Cleanup is complete: the Workbench process is closed, the temporary Hyprland window rule is disabled, AT-SPI reports `false`, and workspace 2, Chrome focus, and the cursor position are restored ([workspace](workspace-after.json), [focused window](active-window-after.json), [cursor](cursor-after.json), [AT-SPI](atspi-enabled-after.txt)). GNOME screen-reader and toolkit-accessibility settings remain `false`, matching their baseline. The only desktop state that could not be restored was the physical monitor: `/sys/class/drm` reports HDMI-A-1 and DP-1/2/3 disconnected, so Hyprland remains on its 1920×1080 headless fallback ([connector status](display-connectors-after.txt)). The Hyprland config checksum is unchanged ([before](hyprland-config-before.sha256), [after](hyprland-config-after.sha256)); I made no monitor or config changes. [SHA256SUMS](SHA256SUMS) covers every captured file in this evidence folder, including the isolated stale-binary artifacts; the checksum list itself is excluded and all entries were verified with `sha256sum -c`.
