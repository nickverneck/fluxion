# Inspect local route — native Wayland UX review

## Environment and setup

- Reviewed the rebuilt `prototypes/workbench-ui/target/debug/electrocad-workbench-prototype` on native Wayland (Hyprland 0.57.2, `xwayland=false`), display scale 1, 3840×2160, RTX 3080.
- The initial running process (PID 390161) mapped to a deleted executable, so I closed it and launched the current rebuilt binary. The tested window sizes were 1000×700 and 1256×756.
- Opened the disposable 101-point Dense crossing route fixture at `/tmp/electrocad-dense-crossing-route/electrocad.json`. No simulation or design edit was made and the project was not saved.
- Used a virtual evdev pointer and keyboard, with Hyprland cursor positioning. No physical pointer or keyboard interaction was verified.

## Results

| Window | Before | Inspect local route at Outbound P1 | Fit scene |
|---|---|---|---|
| 1000×700 | Whole route, 50 m target-plane ruler | Local framing visibly enlarges the P1 endpoint neighborhood; ruler reads 1 m | Whole route restored; ruler reads 50 m |
| 1256×756 | Whole route, 20 m target-plane ruler | Local framing visibly enlarges the P1 endpoint neighborhood; ruler reads 1 m | Whole route restored; ruler reads 20 m |

At both sizes the pinned inspector keeps `Saved · Outbound · P1/101`, coordinates, and the **Inspect local route** button visible together. The action remained visible at the top of Properties while its content was scrolled. Enter activated Inspect after the button had keyboard focus, and Enter activated Fit scene after that button had focus. The ruler and scene framing changed as expected, then returned to the whole-route view. These checks cover the one-neighbor endpoint case; P51 remains unverified.

The hierarchy was reachable from Battery by keyboard. Tab moved focus to Outbound, and Enter selected it. Up/Down navigation also moved through the hierarchy. Space did not select Outbound in the isolated attempt, so Space activation and full Tab traversal through to Inspect were not established in this pass.

## Limits and follow-up

- The Point number field stayed at `1` when I clicked it with the virtual pointer and tried clipboard paste and direct key entry. The cursor was positioned over the displayed field, but it did not show keyboard focus. I could not reach P51 through the Point number/Go path; the shared-crossing role discrimination check is therefore still outstanding.
- One initial virtual pointer click on the visible Outbound hierarchy row at global `(1505, 1187)` closed the app. That first process had no retained exit status or coredump. A fresh launch with `RUST_BACKTRACE=1` produced an empty log; subsequent keyboard role navigation, P1 inspection, and Fit scene checks did not close the app. The initial click-close was not reproduced, so its cause remains unknown.
- The tested viewport shows route centerlines and the metric target-plane reference scale only; it does not establish conductor volume or occlusion behavior.

## Restoration

The app was restarted and left visible with the original saved project at `/tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json`, Battery selected, the whole-route 20 m view, Properties at the top, blank result cards, and no dialog. The window is 1000×700 on workspace 4. The project is marked `SAVED PROJECT`; no save or simulation was run. The AT-SPI status was read back as `false`. The restored screenshot is included below.

## Evidence

- 1000×700: [before](1000x700-outbound-p1-before.png), [Inspect](1000x700-outbound-p1-inspect.png), [Fit scene](1000x700-outbound-p1-fit.png)
- 1256×756: [before](1256x756-outbound-p1-before.png), [Inspect](1256x756-outbound-p1-inspect.png), [Fit scene](1256x756-outbound-p1-fit.png)
- [Restored original project at 1000×700](restored-original-1000x700.png)
