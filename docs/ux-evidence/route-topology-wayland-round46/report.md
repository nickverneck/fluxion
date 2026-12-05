# Native Wayland route topology review — round 46

**Date:** 2026-12-05 (America/New_York)  
**Result:** Split and Del worked at 1000×700 and 1256×756. Midpoint insertion preserved the 3 m route length, selected the inserted point, marked the project unsaved, and cleared the completed run. Removing the inserted point restored the original route and saved-baseline status; the prior results stayed cleared.  
**Build:** `target/workbench-ui/debug/electrocad-workbench-prototype`, SHA-256 `d91071ff1dde983c76a69b19d7412ad63a3a92b53d52134abc771b666fabd698`, built from the current uncommitted source after noticing the previous Round45 binary was stale.  
**Compositor:** Hyprland 0.57.2, HDMI-A-1 3840×2160 at 30 Hz, scale 1. Client was native Wayland (`xwayland=false`) at `(100,100)`.  
**Input:** Hyprland-injected pointer and key events. No physical input was used.

## Fixture and procedure

A temporary V3 project at `/tmp/electrocad-route-topology-round46.json` used two 3-point conductor routes in SI meters:

- Outbound: `(0,0,0) → (0,0,2) → (1,0,2)` m.
- Return: `(0,0.05,0) → (0,0.05,2) → (1,0.05,2)` m.

Each route length is 3 m. The file hash was `0a4452ce5c91ffef430790c4cc1d88c7a92f2b158f4df8523c6f3186703226f5`. It was opened with the native project picker and never saved. The app process and temporary file were removed after testing.

At 1000×700, I opened the Outbound point controls and completed Run #1 to 3600 s (3,600 reports). Before Split, the selected point was P1/3 `(0,0,0)`, the route summary was 3 m, and Results showed the completed run. Split on P1→P2 inserted P2/4 `(0,0,1)`. The route still measured 3 m, as expected for a midpoint inserted on the same straight segment. The header changed to `UNSAVED CHANGES`, the status said `Route midpoint inserted`, Run # disappeared, and the result tiles cleared. [Before Split](before-split-with-run-1000x700.png) · [After Split](after-split-1000x700.png)

Del removed the inserted midpoint. The selected replacement was P2/3 `(0,0,2)`; Next reached the original endpoint P3/3 `(1,0,2)`. Total length remained 3 m. Since the geometry matched the loaded file again, the dirty indicator returned to `SAVED PROJECT`; the old completed result remained cleared. At the endpoint, Next and Del were visibly disabled. [After Del](after-delete-midpoint-1000x700.png) · [P3 endpoint and disabled actions](endpoint-disabled-1000x700.png)

At 1256×756, I repeated Split on P2→P3. It selected the new P3/4 `(0.5,0,2)` and left the hierarchy-derived length at 3.00 m. Del restored P3/3 `(1,0,2)` and the saved baseline. P1/3 `(0,0,0)` was also selected at this size; Prev and Del were visibly disabled there. [Split at 1256×756](after-split-1256x756.png) · [Del restored P3/3](restored-original-1256x756.png) · [P1 endpoint](first-endpoint-1256x756.png)

## Draft and focus checks

At 1256×756, I changed the selected P1 X field draft to `0.25 m` without applying it. The saved summary stayed at `0 m`; `Draft not applied` appeared and Split/Del were dimmed. After resizing to 1000×700, the draft value remained `0.25 m`. Scrolling Properties brought the muted Split/Del controls and truncated compact draft cue into view. This confirms that the draft survived resize and blocked topology edits. [Wide draft state](x-field-clicked-1256x756.png) · [Compact controls](dirty-draft-compact-controls-1000x700.png) · [Compact coordinate value](dirty-draft-compact-scrolled-1000x700.png)

I attempted synthetic Tab/Shift+Tab navigation around the point controls at 1256×756, but focus did not settle into a reliable route-control sequence after pointer navigation; at one point the visible focus moved to Project Name. I therefore do not claim native keyboard focus or reveal validation from this pass. The source/TestPlatform review independently covers rendered active-run and dirty-draft Tab paths. AT-SPI was disabled at baseline (`toolkit-accessibility=false`), so the native disabled descriptions were not inspected; visual endpoint states are captured above.

I also started Run #3 with the unapplied draft present. A capture showed `Running asynchronously toward t = 3600.000 s`; the run completed before I could scroll the Split/Del row into view. I did not attempt a topology action during the active interval, so this pass does not establish native active-run disabling. [Immediate active-run frame](active-run-controls-compact-immediate.png) · [Settled frame](active-run-controls-visible-1000x700.png)

One click targeted the point-number field after a control reflow but landed on Split. The unexpected P4/5 midpoint was visible immediately; I removed it, then removed the prior midpoint and verified the original 3-point route and endpoint. This was a misdirected test click, not a reproduced product defect. No project was saved.

## Cleanup and limits

The Workbench exited without saving. The temporary project and log were deleted; clipboard was empty before and after. Cleanup snapshots show HDMI-A-1 at scale 1, workspace 1, only the original Ghostty client, and cursor `(158,0)`, matching the recorded baseline. Screen-reader speech, physical mouse/keyboard input, active-run Split/Del behavior, and native keyboard focus/reveal remain unverified.

The report and screenshots are synthetic-input review evidence for these two window sizes. They do not validate fractional-scale behavior or broader route editing semantics.
