# V2 route viewport UX review

## Scope

Fresh native Wayland review of the V2 route-only viewport on the explicitly
built workbench executable. The review used the routed fixture
`/tmp/electrocad-v2-ux-critic.json` and checked 1000×700 and 1256×756.

## Results

- Both sizes show only the saved outbound and return route centerlines. No grid,
  battery/load poses, or synthetic conductor diameter appear in V2.
- The two-line badge is fully visible and ends before Fit/Reset at both sizes.
  It states that the view is not to scale and has no component poses, terminal
  locations, or conductor diameter. The same limitations are shown in the wire
  inspector when a conductor is selected.
- Direct route picks select Outbound and Return and update the inspector. A
  blank-canvas click preserves the current Return selection; it does not select
  Battery or Load from an invented viewport pose.
- Fit, Reset, left-drag orbit, and middle-button pan worked. Wheel zoom passed
  in the preceding V2 Wayland pass and was not repeated in this retest.
- The first live review found the disclaimer text ran underneath Fit/Reset.
  Reserving the control area constrained the card but did not wrap the text, so
  the badge now uses an explicit line break. The fresh retest verified the
  complete copy at both target sizes.

No further blocker was found in this focused review. It does not validate
fractional scaling, screen-reader speech, or other still-open renderer and
accessibility work tracked in the backlog.

## Screenshots

- [1000×700 route view](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-1000-open.png)
- [1256×756 route view](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-1256-open.png)
- [Outbound selected](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-outbound.png)
- [Return selected](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-return.png)
- [Blank-canvas miss](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-miss.png)
- [Fit scene](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-fit.png)
- [Reset view](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-reset.png)
- [Orbit and pan](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-1256-orbit.png), [pan](ux-evidence/workbench-v2-route-viewport-wayland/electrocad-v2-explicit-line-1256-pan.png)

## Current geometry-copy clarification (2026-12-04)

The review above records the copy and route-only rendering that existed during that walkthrough. The current viewport and route summary now say that diameter-scaled conductor solids are not rendered. The selected-wire inspector separately shows nominal AWG-derived bare-conductor diameter and says that insulation is excluded. See the [diameter property implementation and retest](ux-evidence/route-bare-conductor-diameter/implementation.md) and the [native copy correction retest](ux-evidence/route-bare-conductor-diameter/copy-correction-wayland.md).
