# Fresh Workbench UX critic — round 57

**Date:** 2026-12-08 (America/New_York)<br>
**Revision:** `0355fc052f470dceb02b6dc0c413436e64afc65b`<br>
**Source SHA-256:** `794743f6dee3b829bda969d50a97e14c217a03c9f55f73605db987d04a76b234`<br>
**Production binary SHA-256:** `832aedf787392ff0e3112266e6a87981582b7f45721f4eb88c360d396a9879d1`<br>
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at 30 Hz, scale 1.<br>
**Outcome:** One new P3 status-feedback defect reproduced; no project file was saved or changed.

## Walkthrough

The requested production binary ran as a temporary floating Wayland client at **1000×700** and **1256×756**. The 1000×700 Design view showed the default battery, two copper AWG 12 wires, load, inspector, Library, and a not-to-scale routed preview. Selecting each hierarchy item updated its matching inspector. Library navigation and camera controls were available; +X, Fit, and Reset actions worked. At the compact size, the project name is ellipsized in its field; the full name is visible at 1256×756. The visible Library cue says more content is below and can be reached by scrolling or Tab.

The one-hour run completed at 3600 s and retained 3600 reports. The UI showed 1.992 A, 47.841 V, 90.04% SOC, 25.33 °C on both conductors, and a −2.976059931825148e−8 J residual. Previous/Next changed the selected sample from 3600 to 3599 and back. J, Wh, and kWh display choices updated the displayed units. The lower Results view exposed the cumulative energy ledger and residual-tolerance assessment. These are interface observations, not an independent validation of the physical model.

At both sizes, Tab/Shift+Tab reached all four chart groups and the current-density details disclosure. Focused chart descriptions retained series meaning and showed the P3 #61 Y-axis padding explanation. Expanding and closing the disclosure worked. Project title, run completion, selected sample during focus-only navigation, report count, and all eight ledger entries remained unchanged at both sizes; see [compact state comparison](state-invariance-1000x700.json) and [wide state comparison](state-invariance-1256x756.json). Orca is not installed, so spoken screen-reader output was not tested.

## Finding

### P3 — A prior Open-cancel message hides the later Save As-cancel message

**Reproduction:** At 1000×700, activate **Open** and cancel the native Wayland `xdg-desktop-portal-gtk` file picker. The app shows “Open canceled · current design preserved.” Then activate **Save As** and cancel its native picker. The picker closes, but the visible and accessible status still says “Open canceled · current design preserved,” rather than “Save As canceled · current project unchanged.” The project title and four hierarchy rows stayed unchanged, and no file was written.

Evidence: [Open picker](open-project-picker-open-fullscreen.png), [state after Open cancellation](open-project-after-cancel-nodes.json), [Save As picker](save-as-picker-open-fullscreen.png), and [state after Save As cancellation](save-as-after-cancel-nodes.json). The picker is a separate native Wayland client. The AT-SPI bridge exposed its application root but no named controls, so I used a compositor-injected virtual-pointer click on its visible Cancel button. This was synthetic input, not a physical mouse action.

**Cause and bounded fix:** `request_save_project_as` sets the Save As cancellation notice at `prototypes/workbench-ui/src/main.rs:9697`, but `project_panel_feedback` checks the retained `open_canceled` flag first at `prototypes/workbench-ui/src/main.rs:14528` and returns that older message before reading the newer notice. Clear `project_open_canceled` when Save As begins or give the latest notice precedence; add a sequential Open-cancel then Save-As-cancel regression case.

## Scope and limitations

- Viewport camera controls were activated, but viewport mesh picking was not tested in this pass.
- Active-run simulation Cancel was not exercised. The focused project-action walkthrough stopped after capturing the stale Save As status; [assessment](project-actions-cancellation-assessment.json) records this explicitly.
- The Save button was not activated, and no project was saved. Open and Save As were only canceled.
- Input used AT-SPI activation, Hyprland-injected keyboard shortcuts, and a synthetic virtual pointer. No physical mouse or keyboard was used.
- Orca spoken output and fractional/high-DPI scaling were not tested.

No other new actionable issue was reproduced. No source or backlog file was edited. The production executable and source hashes above match the target for this review. The older preexisting round54 report used a different executable (`3035c34f…`) and source (`abb2d00b…`), so it was not used as evidence for this current-binary pass.

## Evidence and cleanup

Primary evidence for the clean pass is stored at this directory's top level. `attempt1/` preserves an early exploratory pass whose compact-size focus harness initially encountered an already-open disclosure; it is not the final chart-focus result. `attempt2-setup-failure/` through `attempt6-hypr-mouse-event-noop/` preserve intermediate harness/input diagnostics; the report's claims use the top-level final screenshots and state captures.

The Workbench process was closed without saving. Original clients, active workspace 4, cursor position `(3839, 1080)`, monitor mode/scale, screen-reader and toolkit-accessibility preferences, AT-SPI state, and Hyprland config checksum match the baseline. See [restoration check](restoration-check.json). The remaining `xdg-desktop-portal-gtk` process has no open client and was left running as a desktop service. The manifest covers all files in this evidence directory except itself.
