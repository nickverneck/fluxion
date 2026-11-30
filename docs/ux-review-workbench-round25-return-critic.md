# Independent wire-inspector UX critique — round 25 Return traversal

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2, native Wayland (`xwayland=false`)<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1 and 30 Hz<br>
**Client sizes:** 1000×700 and 1256×756

## Scope and setup

This fresh pass independently exercised P1 #31 with the Return conductor selected. The test used real Tab, Shift+Tab, and Return-key events through the existing `/tmp/electrocad-wtype` binary and temporary `/dev/uinput` pointer/wheel devices. Three isolated workbench instances ran only on workspace 3. The pre-existing Ghostty and Chrome clients were not moved or closed; no project was saved and the clipboard was not accessed.

## Results

**Pass: Return focus is revealed at both client sizes.** At 1000×700 and 1256×756, the Properties panel was wheel-scrolled to its lower content while focus remained on Single Step. Tab revealed Copper at the top of the inspector with its full focus ring. The Return editor showed its own initial-temperature value and the shared ambient and convection values.

**Pass: all 12 Return stops are keyboard reachable in both directions.** At each size, real forward and reverse traversal reached Copper, Aluminum, AWG input/Apply, length input/Apply, initial-temperature input/Apply, shared ambient input/Apply, and shared convection input/Apply. Captures were made after a two-second settle at every stop. Focus outlines remained fully visible. Moving between an input and its Apply button did not scroll the panel. Tab beyond Convection Apply continued to the next global focus stop, and Shift+Tab from Copper returned to Single Step. See the 1000×700 [forward](ux-evidence/workbench-round25-critic-return/return-1000-forward-01-copper.png) and [reverse/boundary](ux-evidence/workbench-round25-critic-return/return-1000-reverse-12-copper.png) captures, and the equivalent [1256×756 forward](ux-evidence/workbench-round25-critic-return/return-wide-forward-01-copper.png) and [reverse/boundary](ux-evidence/workbench-round25-critic-return/return-wide-reverse-12-copper.png) captures. The complete per-stop sequence is in `docs/ux-evidence/workbench-round25-critic-return/`.

**Pass: Return keeps its per-conductor initial-temperature value.** In a separate unsaved instance, Outbound initial temperature was changed to 35 °C and Apply displayed “Outbound wire initial temperature updated · next run starts at t = 0 s.” After selecting Return, its initial-temperature field remained 25 °C. See [applied Outbound edit](ux-evidence/workbench-round25-critic-return/return-outbound-temperature-applied-35c.png) and [Return draft](ux-evidence/workbench-round25-critic-return/return-draft-isolation-applied-35-vs-25.png).

**Pass: one-hour completion and Results-tab traversal.** With Return selected, the built-in one-hour run completed at 3600 s with 3600 reports. Results showed 1.992 A, 47.841 V terminal voltage, 90.04% SOC, 25.33 °C on both wires, and a −2.976e−8 J residual. After scrolling Properties down and activating Results, Tab revealed Copper with a full ring; Shift+Tab returned to Results. This spot check was at 1000×700; the implementation review separately covers this route at 1256×756. See [completed Return run](ux-evidence/workbench-round25-critic-return/results-run-1000.png), [Tab from Results](ux-evidence/workbench-round25-critic-return/results-tab-copper-entry-1000.png), and [Shift+Tab exit](ux-evidence/workbench-round25-critic-return/results-tab-shift-tab-exit-1000.png).

**Follow-up confirmed: wide-short hierarchy clipping remains.** At 1256×756, the Design hierarchy showed the Outbound row and a clipped portion of the next row. This is the separately tracked P1 #32 issue; it did not prevent the selected Return inspector from being tested.

## Cleanup and limits

All temporary workbench processes were closed. Workspace 2 is active, workspace 3 is empty, the original clients remain on workspaces 1 and 2, and the cursor was restored to its original position. Temporary critic scripts, screenshots, and uinput devices were removed; the pre-existing wtype extraction under `/tmp/electrocad-wtype` was preserved. This was a single-monitor scale-1 review; it does not cover screen readers or high-DPI transitions.
