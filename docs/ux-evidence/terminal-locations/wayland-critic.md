# Native Wayland UX/accessibility critique: terminal locations

**Date:** 2026-12-06
**Reviewer:** Fresh, independent Wayland critic
**Result:** The V1 fallback, V5 anchor-only view, and V5 routed view render as labeled. One partial-terminal accessibility/clarity gap is open in P2 #39 of [the backlog](../../backlog.md).

## Environment and setup

- Hyprland 0.57.2, `WAYLAND_DISPLAY=wayland-1`, native client (`xwayland=false`). The Workbench used GPUI with its direct-wgpu viewport.
- Focused output HDMI-A-1: 3840×2160, scale 1, 30 Hz.
- Disposable Workbench PID 341688 ran on workspace 3, positioned at (100,100). Hyprland reported exact client sizes of 1000×700 and 1256×756.
- AT-SPI and toolkit accessibility were temporarily enabled because their starting values were false; screen-reader preference stayed false. The original values were restored after the review and verified in [accessibility-restore.json](accessibility-restore.json).
- All project fixtures were valid temporary JSON files in `/tmp/electrocad-terminal-locations-critic/`; none were saved from the Workbench or written into a user project. Fixture construction is documented in [make_fixtures.py](make_fixtures.py), and captured AT-SPI trees/input events are in the corresponding JSON files and [input-log.jsonl](input-log.jsonl).

| Fixture | SHA-256 |
|---|---|
| V1, no saved geometry or locations | `6e9d6b3028ef2096589c36ceebfb1ed7f2406f06463be238de44ef3edea79fb1` |
| V5, locations only | `608ca833f72e902ccffce9bc91228a2b9296ca7a573a2d6aa622b998e7ed5b28` |
| V5, routes and locations | `9950fc63e7b0fa362a6a9e55fe4d431e1af7192e61997747fc1a19813c6ac0a8` |
| V5, no Load locations, for empty-state check | `b8a5f706fce3133c265dc399b1e7a6fe706ed24f25fecfc8fd58fdd6d36bfb79` |

## Observed behavior

### V1 with no geometry or locations

The schema-V1 fixture retained the familiar illustrative grid, battery/load shapes, and wire loop at both tested sizes. It showed the `3D LAYOUT PREVIEW · NOT TO SCALE · NO FIELD DATA` badge and no project-space location list, ruler, or terminal markers. Selecting Load showed that no terminal position is saved and none is inferred. See [1000×700](v1-loaded-1000.png) and [1256×756](v1-loaded-1256.png), with their AT-SPI trees in [v1-loaded-1000.json](v1-loaded-1000.json) and [v1-loaded-1256.json](v1-loaded-1256.json).

### V5 anchor-only

With only three saved locations and no conductor routes, the V5 view showed the `PROJECT SPACE · TERMINALS` badge and three location symbols. The V1 grid and illustrative bodies were absent. There was no scale ruler. Fit and Reset controls were visible and their AT-SPI actions activated successfully at 1256×756; see [the reset capture](anchor-only-reset-1256.png) and [snapshot](anchor-only-reset-1256.json). The compact 1000×700 capture also shows the badge and unscaled symbol-only scene: [anchor-only view](anchor-only-1000-loaded.png).

Selecting Battery showed `48 V · 20 Ah` in the hierarchy and its saved positive/negative locations in Properties. At 1000×700, the second location initially sat below the visible Properties area; one Properties Down action revealed both rows, and the arrow retained a visible focus outline. See [Battery after scroll](anchor-only-battery-scrolled-1000.png) and [AT-SPI values](anchor-only-battery-scrolled-1000.json). Selecting Load showed the 24 Ω model value and saved terminal A position, `x = 1.4 m; y = 0 m; z = 0.35 m`, in [the Load capture](anchor-only-load-1000.png) and [tree](anchor-only-load-1000.json).

To probe the old scene-picking path, I selected Load and clicked the old V1 battery-body area at local viewport coordinate (380,350). Load remained selected, and the V5 marker list remained mounted: [snapshot](anchor-only-hidden-pick-1000.json). This establishes that the former illustrative body did not pick through the V5 symbol-only view for this point; it does not test every canvas coordinate.

### Explicit empty location state

A second temporary V5 file retained Battery locations but omitted every Load location. Selecting Load displayed `No explicit terminal locations for Load`, with the accessible description: “No terminal location is saved for this component. The workbench does not infer a position.” This was visible and exposed through AT-SPI at both sizes: [1000×700](missing-load-selected.png), [1256×756](missing-load-1256.png), [1000 snapshot](missing-load-selected.json), and [1256 snapshot](missing-load-1256.json).

### V5 routed

The routed V5 view showed two saved centerlines with the two saved location symbols in one frame, plus a `1 m` reference scale. The badge explicitly said `ROUTES + TERMINAL LOCATIONS`; the accessible descriptions state that component bodies, terminal surfaces, contact, and connectivity are not shown or inferred. The fixture intentionally offsets saved terminal positions from route endpoints, and the screenshot does not draw component bodies or imply contact. See [1000×700](routed-1000.png) and [1256×756](routed-reset-1256.png), with [1000 snapshot](routed-1000.json) and [1256 snapshot](routed-reset-1256.json). Fit and Reset were activated at 1256×756; saved routes and markers remained visible after each.

## Accessible names and exact SI coordinates

At both viewport sizes, the V5 canvas exported a `list` named `Project-space terminal location symbols`. Its children were non-focusable `list item`s, with role, stable instance ID, terminal name, exact coordinates, and an explicit no-contact description.

**Anchor-only children** (three entries):

- **Name:** `Battery terminal positive, instance electrocad:fixed:battery:v1 location symbol`
  **Description:** `Battery terminal positive, instance electrocad:fixed:battery:v1. Explicit project-space terminal location symbol at x = -1.25 m; y = -0.6 m; z = 0.15 m. The symbol has no physical size or terminal surface and does not imply contact, connectivity, or current direction.`
- **Name:** `Battery terminal negative, instance electrocad:fixed:battery:v1 location symbol`
  **Description:** `Battery terminal negative, instance electrocad:fixed:battery:v1. Explicit project-space terminal location symbol at x = -1.25 m; y = 0.6 m; z = -0.1 m. The symbol has no physical size or terminal surface and does not imply contact, connectivity, or current direction.`
- **Name:** `Resistive load terminal A, instance electrocad:fixed:resistive-load:v1 location symbol`
  **Description:** `Resistive load terminal A, instance electrocad:fixed:resistive-load:v1. Explicit project-space terminal location symbol at x = 1.4 m; y = 0 m; z = 0.35 m. The symbol has no physical size or terminal surface and does not imply contact, connectivity, or current direction.`

**Routed children** (two entries):

- **Name:** `Battery terminal positive, instance electrocad:fixed:battery:v1 location symbol`
  **Description coordinates:** `x = -0.6 m; y = 1.2 m; z = 0.4 m`.
- **Name:** `Resistive load terminal A, instance electrocad:fixed:resistive-load:v1 location symbol`
  **Description coordinates:** `x = 2.7 m; y = 0.85 m; z = 0.55 m`.

Full strings and list bounds are preserved in the linked JSON snapshots above. V1 had no location-symbol list.

## Findings and limits

1. **New P2 follow-up: partial terminal locations are silently incomplete in Properties.** In the anchor-only file, Load A is present but Load B is intentionally absent. Properties displays A and its exact coordinates but gives no missing-B row/state. This differs from the clear explicit empty state when a component has no locations at all. The canvas list correctly contains only saved locations; the gap is specifically the selected component’s inspector. See [the partial Load inspector capture](anchor-only-load-1000.png), [AT-SPI tree](anchor-only-load-1000.json), and [P2 #39](../../backlog.md).
2. **Compact hierarchy clipping was observed and is already tracked.** At 1000×700 the selected hierarchy row is 60 px high while the visible list area is about 47 px; depending on scroll position its label or secondary value is clipped. The existing pinned hierarchy Up/Down controls make rows reachable. This is not added again; see P1 #14–15. Physical wheel/trackpad input was not exercised, and P2 #8 remains open.
3. **No other overlap or focus surprise was observed in the requested states.** At 1256×756 the scene badge, Fit/Reset controls, scale ruler (routed only), inspector, and simulation controls did not overlap or clip. At 1000×700, anchor Battery rows required the existing Properties scroll action, while the routed Load coordinates and explicit empty state remained legible. Informational marker nodes were not keyboard-focusable; invoking the Properties scroll button moved focus to it and displayed its focus outline. Fit/Reset and marker checks did not modify project data or simulation results.

This review used compositor-injected pointer/keyboard events and AT-SPI actions. It did not use physical pointer/trackpad input, Orca speech, another display scale, another compositor, or test every canvas hit-test coordinate. No automated tests were run as part of this UX review.
