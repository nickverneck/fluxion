# Route inspector discoverability retest

Environment: native Wayland under Hyprland, 3840×2160 output at scale 1. The ElectroCAD prototype ran in a 1000×700 floating window for the compact pass and 1256×756 for the wide pass. Fixture: `/tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json` (70-point outbound route).

## Results

- Opened the saved fixture without saving. Selected Outbound wire and navigated with the visible point-number control to saved point 70. The design stayed marked `SAVED`; simulation status remained `Project opened · next run starts at t = 0 s`, with no simulation started.
- At 1000×700, the pinned summary displayed `Saved · Outbound · P70/70` on one line and `x 69 m · y 0 m · z 0 m` on the next. The role, point, and coordinates did not wrap or clip. See `compact-p70.png`.
- At 1256×756, the same summary fit without wrapping or clipping. `Scroll` and both arrow controls remained visible. See `wide-p70.png`.
- Scrolling the inspector body to its end left the summary pinned. At the lower boundary, the Down control appeared disabled; the body showed the final model-assumptions block. See `compact-inspector-bottom.png`.
- A top-boundary attempt did not give a clear visual state for the Up control, so that boundary is unverified. The property body did move independently of the header during pointer scrolling.
- Keyboard activation is unverified. No Enter or Space was pressed because a visible focus ring on the Up or Down arrow was not established.
- No route coordinates were edited or applied, no project save occurred, and no run/step action was activated. The point selector was used only to load saved P70 for inspection. After capture, I reopened the fixture without saving and restored Battery selection. The project remains marked `SAVED`.

## Evidence

- `compact-p1.png`: 1000×700 summary at saved P1.
- `compact-p70.png`: 1000×700 summary at saved P70.
- `compact-inspector-bottom.png`: compact viewport after scrolling to the inspector's lower boundary.
- `compact-inspector-after-up-attempt.png`: compact viewport after the top-boundary attempt; Up state remains inconclusive.
- `wide-p70.png`: 1256×756 summary at saved P70.

### Keyboard focus check

Opened the command palette from Commands, closed it with Escape, then pressed Tab once. The visible focus ring moved to the Design tab, not a Scroll arrow. I stopped without pressing Enter or Space; keyboard scroll activation remains unverified. `wide-keyboard-tab-focus.png` records the focus result.

## Final state

Reopened the saved fixture without saving, restored Battery selection, and returned the window to 1000×700 on WS4. Final status remains `Project opened · next run starts at t = 0 s`; all simulation metric tiles are blank. See `final-restored-1000.png`.
