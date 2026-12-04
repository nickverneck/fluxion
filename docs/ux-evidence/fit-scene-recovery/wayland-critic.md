# Fit scene recovery — native Wayland critic

**Date:** 2026-12-04
**Scope:** Live review of the visible **Fit scene** control after local inspection of a saved route point, at 1000×700 and 1256×756.

## Environment and method

- Hyprland 0.57.2, native Wayland (`xwayland=false`), NVIDIA GeForce RTX 3080, 3840×2160 display at scale 1.
- Built the current Workbench source and launched a separate debug instance (PID 316794) on workspace 4. The window was floated and resized to the exact client sizes; the protected user window PID 259162 remained at `[100,100]`, 1256×756 on workspace 3.
- Copied the tracked fixture [`70-point-outbound-route.json`](../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json) to `/tmp/electrocad-fit-scene-review/70-point-outbound-route.json` and opened that exact path through the project Path field. The project name became **70 point outbound context UX fixture**; the hierarchy showed the 17.93 m outbound route and 1.02 m return route.
- Ran a disposable 3 s simulation with Run Until to establish a retained result before exercising camera actions. The result had three reports and showed `Complete · reached t = 3.000 s` / Run #1. This did not edit or save project design inputs.
- Selected outbound P35 of 70 (`x=8.5 m, y=0.05 m, z=0.34 m`) through the route-point field and visible Go action, then activated **Inspect route**. The inspector had to be scrolled until Go was inside its viewport; an earlier offscreen action attempt left P1 selected and was discarded. The successful run confirmed `Saved · Outbound · P35/70` before camera inspection.
- Activated the actual painted **Fit scene** control using Hyprland compositor virtual-pointer input at each size. This is synthetic pointer input, not a physical mouse or trackpad action. AT-SPI was enabled temporarily to inspect exposed UI state, then restored to `false`; `toolkit-accessibility=true` and `screen-reader-enabled=false` were restored to their original values.

## Results

At **1000×700**, local inspection changed the viewport reference scale from 5 m to 20 cm at the camera target plane and showed only the neighborhood around P35, with the route continuing beyond the right edge. Clicking Fit scene returned the scale to 5 m and brought the complete route into the viewport. The P35 marker stayed selected; the project name, saved state, outbound hierarchy selection, `Complete · reached t = 3.000 s`, Run #1, and live result metrics remained present.

At **1256×756**, the same local-to-fit transition passed. The full route fit within the viewport after the click, while the P35 selection and completed result remained available. No design property or route coordinate changed, and the project was not saved.

## Evidence

- [1000×700, local P35 view](1000x700-local.png)
- [1000×700, after Fit scene](1000x700-fit.png)
- [1256×756, local P35 view](1256x756-local.png)
- [1256×756, after Fit scene](1256x756-fit.png)

## Limits and cleanup

This review verifies the visible transition on the RTX 3080 at the two requested sizes. It does not test physical pointer hardware, Wayland device recovery, or high-DPI scaling above 1×. One initial attempt to launch the GUI detached from its shell exited without diagnostics; running it in a PTY worked. The only interaction retry was the offscreen Go control noted above; scrolling it into view made point selection succeed.

The dedicated PID 316794 was closed, workspace 2 restored as active, and `org.a11y.Status.IsEnabled` restored to `false`. PID 259162 stayed on workspace 3 at its original position and size. The temporary project copy remains only under `/tmp`.
