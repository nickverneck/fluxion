# Compact route controls: native Wayland critic

## Setup

- Reviewed a fresh Workbench process (PID 13721, native Wayland, `xwayland=false`) on Hyprland 0.57.2, at scale 1. The disposable window was placed at `(100, 100)` and resized to exactly 1000×700 and 1256×756.
- Opened a copy of the 70-point outbound-route fixture from `/tmp`; no project or design edit was saved.
- Completed Run #1 at exactly 3.000 s with three reports before route navigation. The initial dashboard showed 4.715 A, 47.623 V, 99.98% SOC, 25.03/25.03 °C and a 1.047e−13 J residual. The pre-navigation Results snapshot records battery chemical decrease 678.931102328535 J, battery internal-resistance heat 5.335039834595918 J, load energy 666.8799793244897 J, aggregate wire stored heat 6.659063156095929 J, net wire-to-ambient convection 0.05702001335331468 J and numerical residual 1.046523978588287e−13 J in [run values](compact-layout-native-critic/01-run-complete-values.json).
- Inspection and focus evidence used AT-SPI; text entry used Hyprland-generated keyboard input; visible button activation used Hyprland’s virtual pointer. No physical keyboard, mouse or screen reader was used. AT-SPI emitted AccessKit adapter `AddAccessible`/`RemoveAccessible` signature warnings during tree changes. Names, focused states, and bounds were still returned. One initial Next `Action.Click` returned success without changing the point; I used visible compositor pointer clicks for the navigation acceptance checks.

## Results

### 1000×700

- The visible route-card buttons **Inspect** and **Point controls** do not overlap. Their AT-SPI bounds are `(797, 208, 90, 29)` and `(891, 208, 90, 29)`, leaving a 4 px gap. The screenshot confirms the visible glyphs are separate: [revealed P1 controls](compact-layout-native-critic/03-point-controls-revealed-1000x700.png).
- Activating **Point controls** focuses Point number and shows the Point-number label, field, Go, Previous and Next together. Go to P36 keeps Point number focused. P36→P37→P36 succeeds with pointer input; the whole group and the label remain in the Properties viewport, and focus follows Next then Previous. See [P36](compact-layout-native-critic/go-p36-settled-1000x700.png), [P37](compact-layout-native-critic/next-p37-settled-1000x700.png) and [back to P36](compact-layout-native-critic/previous-p36-settled-1000x700.png), with corresponding machine-readable bounds JSON.
- **Blocker: direct Go from P36 to P65 does not reveal the controls.** The Point-number entry remains AT-SPI-focused after Go, but its reported bounds are y=530–559; Go is y=534–559 and Previous/Next are y=560–585. In the screenshot, the Properties content viewport ends near y=480, so the focused field, label and navigation row are clipped. This remains true in both the immediate capture and after a 450 ms settle: [immediate](compact-layout-native-critic/go-p65-immediate-1000x700.png), [settled](compact-layout-native-critic/go-p65-settled-1000x700.png), [settled bounds](compact-layout-native-critic/go-p65-settled-1000x700.json).
- A later click aimed at the hidden Next bounds did not advance P65; afterward the group had moved into view. Explicitly activating **Point controls** then focused the number field and showed all five elements. With that recovery, P65→P66→P65 worked and focus followed Next/Previous. See [recovered P65](compact-layout-native-critic/manual-reveal-settled-1000x700.png), [P66](compact-layout-native-critic/manual-next-p66-settled-1000x700.png) and [back to P65](compact-layout-native-critic/manual-previous-p65-settled-1000x700.png).
- Point-number focus after Go is confirmed by AT-SPI. When the P65 control group is clipped, this focus is outside the visible Properties region and has no visible focus ring. Separately, focusing the P65 X-coordinate field succeeds but leaves it below the viewport at y=495. One **Scroll Properties downward** action moves that field to y=431; the screenshot shows it in view at [coordinate editor after scrolling](compact-layout-native-critic/coordinate-x-scroll-1-1000x700.png). The coordinate editor remains reachable through Properties scrolling.

### 1256×756

- **Inspect** and **Point controls** do not overlap; their bounds are `(977, 189, 126, 29)` and `(1107, 189, 126, 29)`. See [wide controls](compact-layout-native-critic/point-controls-baseline-1256x756.png).
- Go to P36 followed by Next→P37→Previous→P36 succeeds. Go from P36 directly to P65 also leaves Point number focused and all five controls visible; P65→P66→P65 succeeds without reactivating Point controls. Focus follows the Go/Next/Previous action, and the visible bounds remain within the taller Properties viewport. See [P36](compact-layout-native-critic/go-p36-settled-1256x756.png), [P37](compact-layout-native-critic/next-p37-settled-1256x756.png), [P36 again](compact-layout-native-critic/previous-p36-settled-1256x756.png), [direct Go to P65](compact-layout-native-critic/go-p65-manual-settled-1256x756.png), [P66](compact-layout-native-critic/next-p66-settled-1256x756.png) and [back to P65](compact-layout-native-critic/previous-p65-settled-1256x756.png).

The completed 3 s status and bottom dashboard values stayed visible throughout the route navigation. I did not reopen Results after the final navigation to re-read its detailed ledger rows, so the exact ledger values above are the pre-navigation capture.

## Follow-up

Keep the compact direct-Go case open. TestPlatform passed, but native Wayland does not show the full point-controls group after P36→P65 at 1000×700, even after settling. Fix and recheck the native scroll request after the selected-point context changes; require the Point-number label, field, Go, Previous and Next to be visible without pressing **Point controls** again. Also retest immediate and settled bounds at P36/P65 and preserve the documented Go focus on Point number. The 1256×756 path, compact labels and coordinate editor scrolling passed this review.

## Cleanup and machine-readable evidence

- The disposable Workbench and portal dialog are closed. Workspace 2 is active, only the pre-existing Ghostty remains, the cursor is `(1920, 1080)`, AT-SPI is `false`, toolkit accessibility is `true`, and screen-reader preference is `false`. The temporary fixture copy was removed. No existing application window was targeted.
- Immediate/settled screenshots have matching JSON snapshots with AT-SPI control bounds and focus states in this directory. The pre-navigation result and energy values are in [01-run-complete-values.json](compact-layout-native-critic/01-run-complete-values.json).
