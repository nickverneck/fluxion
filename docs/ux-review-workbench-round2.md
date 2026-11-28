# UX review: ElectroCAD workbench follow-through

## Scope and evidence

I inspected the running GPUI/wgpu prototype on Linux/X11, including the current
view and completed-run state. I used XTest input and app-only window captures;
the captures were temporary and are not checked into the repository. I restored
the display to 3840×2160, returned the app to the tiled layout, restored focus
to the original terminal, and closed only the fresh app instance launched for
the 1920×1080 check.

| Check | Actual app client size | Result |
|---|---:|---|
| Tall X11 view | 1259×2106 | Full circuit loop and side-panel content visible. |
| 1280×800 display | 1256×756 | Center viewport and bottom metrics visible; hierarchy and inspector content clipped vertically. |
| 1920×1080 display | 1876×1036 | All four hierarchy entries, full inspector, viewport controls, and result strip visible without overlap. |
| Narrow window | 756×556 | Header/viewport labels collide, status text runs off the edge, and both side panels clip heavily. |

In the tall window I selected **Outbound wire** with the mouse; its inspector
values and viewport highlight changed. I zoomed the viewport and pressed Enter
on the focused **Fit scene** control; the scene returned to its fitted view. At
1920×1080 I ran the simulation; it completed and showed **RUN #1**, 3600 s,
current, terminal voltage, SOC, wire temperature, and energy residual. I then
zoomed and clicked **Reset view**; the original camera framing returned.

At 1280×800, the app client was 1256×756 rather than exactly 1280×800 because
the X11 window manager reserves borders and a small margin. At 1920×1080, the
app client was 1876×1036 for the same reason. I also captured the 756×556
narrow-window behavior. I did not exercise 1920×1080 twice, screen-reader
behavior, Wayland, high-DPI transitions, viewport picking, GPU-error recovery,
or viewport orbit in this round. Error recovery was not fault-injected.

## Findings and prioritized tasks

### P1 — Finish responsive behavior and prevent clipped side panels

The 1920×1080 layout is readable. At 1256×756, the lower hierarchy rows and
bottom project-status content are outside the visible panel, while the
inspector stops after **Length** and clips the following properties. At
756×556, the center title collides with the viewport subtitle, the viewport
banner competes for space with **Fit scene** and **Reset view**, and the long
simulation-status text overflows the right edge. The fixed side-panel widths
leave too little room for the viewport and its controls.

**Tasks**

- Keep the P1 #17 size-validation item open until all hierarchy and inspector
  content is reachable at 1280×800 and at the supported narrow size.
- Add vertical scrolling or another explicit way to reach all hierarchy and
  inspector content on short windows.
- At narrow widths, collapse panels into tabs or a compact drawer, or enforce a
  documented minimum window size before the center viewport becomes unusable.
- Reflow or shorten the viewport title, subtitle, banner, and camera controls so
  they never overlap. Keep simulation status and metric labels within bounds.
- Repeat visual checks at 1280×800, 1920×1080, and a narrow/tall size after the
  layout changes.

### P1 — Add the view-oriented X/Y/Z gizmo

The viewport shows a small, unlabeled axis cross near the scene. Source review
shows it is fixed in world coordinates; it does not identify X, Y, or Z or
expose a view-alignment action. It is not a camera-aligned orientation gizmo.
I did not verify the cross during orbit.

**Tasks**

- Add a compact corner gizmo with readable X/Y/Z labels that follows camera
  orientation and is visually separate from world-space scene cues.
- Make axis selection snap to a documented canonical view, and verify that
  orbit, resize, and high-DPI rendering keep the gizmo legible.
- Keep the gizmo clearly view-oriented; do not imply a physical coordinate
  scale or project coordinate system.

### P1 — Show the energy-residual tolerance with the result

The completed result displays `−2.976e−8 J`, but no tolerance or pass/fail
context accompanies it. A user cannot tell from the result strip whether that
residual meets the model's stated numerical acceptance.

**Tasks**

- Display the active energy-balance tolerance alongside the residual, or provide
  a visible detail view with the same information.
- Show the system boundary and distinguish stored wire heat from heat leaving
  the system, consistent with the engine's ledger metadata.
- Keep the units and numeric residual visible at compact sizes.

## Partial verification

- **P1 #20, camera fit:** The live **Fit scene** action worked after zoom in the
  tall X11 window. **Reset view** worked after zoom at 1920×1080. The full scene
  was visible at the tall, 1256×756, and 1876×1036 client sizes; the 756×556
  narrow layout clipped it along with other viewport content. Camera-bound
  tests cover multiple aspect ratios. Live fit/reset after pan/orbit and repeat
  validation after resize remain open.
- **Keyboard and accessibility:** Fit activation by Enter worked and its focus
  outline was visible. The hierarchy's mouse selection worked. I did not verify
  all keyboard paths or use a screen reader, so no assistive-technology support
  claim is made.
- **Viewport failure state:** The current build has an error overlay, but I did
  not force a draw failure or verify recovery clearing.

## Current limits

This review covers the illustrative demo layout, not editable CAD workflows or
physics correctness. The preview is not physical geometry and has no object
picking or field data. Wayland, screen-reader behavior, high-DPI transitions,
and failure recovery still require separate validation. See the [prioritized
backlog](backlog.md) for implementation status.
