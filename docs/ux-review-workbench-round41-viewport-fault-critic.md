# Round 41 — viewport fault feedback independent UX review

Date: 2026-11-30

## Environment and scope

The workbench ran as a native Wayland client under Hyprland 0.57.2 on
`HDMI-A-1` at 3840×2160, scale 1 (`xwayland=false`). The test used workspace 3;
workspace 1's Ghostty and workspace 2's two Chrome windows were left intact.
No project was saved and no simulation was run.

I attempted a nested Hyprland session at scale 1.25 inside Bubblewrap, with
`/dev/dri/card1` hidden and only `/dev/dri/renderD128` exposed. Aquamarine
opened the render node, then Hyprland aborted in `CHyprOpenGLImpl` during
renderer initialization (exit 134). A second attempt with `AQ_NO_MODIFIERS=1`
failed at the same stage. Neither attempt changed the parent monitor topology
or left a nested client running. I stopped the nested test there.

## Fault feedback

Both injected paths were exercised on the parent Wayland session:

- `ELECTROCAD_VIEWPORT_FAULT=init-once` displayed an orange
  “Viewport unavailable” message that named the initialization failure and
  894×577 px render target. The message was visible in the captured frame; the
  next successful real draw restored the illustrative 3D scene and cleared
  the message.
- `ELECTROCAD_VIEWPORT_FAULT=draw-once` displayed the corresponding draw
  failure and the same target dimensions. The real scene returned after the
  monitor observed the error and requested a redraw.

Each filtered client log contains exactly two viewport status lines: one
injected failure and one successful recovery. The message sits at the bottom
of the preview, has adequate contrast against the scene, and does not cover
the side panels or simulation controls. I found no fault-feedback UX blocker.

## Layout pass

I floated and resized the same client to 1000×700 and 1256×756 logical pixels.
The scene and camera widget remained inside the preview, and the simulation
bar stayed visible without overlapping the viewport. At 1000×700 the Battery
inspector continues below the visible fold; at 1256×756 the visible Battery
controls fit. The hierarchy's pinned “Scroll for roles” cue remains visible
at the shorter size. These observations do not validate physical wheel or
trackpad input.

No new UX backlog item was warranted by this pass. Existing short-window
inspector scrolling and physical hierarchy scrolling follow-ups remain
separate.

## Scale limitation

The client logs `wp_fractional_scale_v1.preferred_scale(120)` on the parent
session. This confirms scale 1 only; no `preferred_scale(150)` was observed.
Fractional Wayland scaling remains open under backlog P1 #4. The nested
compositor crash is an environment limitation, not evidence that the GPUI
client rejected a fractional-scale event.

## Evidence

The fault screenshots are full 3840×2160 parent-output captures. Normal layout
captures are exact-size crops.

- Initialization failure and recovery: [error frame](ux-evidence/workbench-round41-fault-critic/init-error.png), [recovered viewport](ux-evidence/workbench-round41-fault-critic/init-recovered.png), and [filtered protocol/status log](ux-evidence/workbench-round41-fault-critic/init-protocol-and-fault-log.txt).
- Draw failure and recovery: [error frame](ux-evidence/workbench-round41-fault-critic/draw-error.png), [recovered viewport](ux-evidence/workbench-round41-fault-critic/draw-recovered.png), and [filtered protocol/status log](ux-evidence/workbench-round41-fault-critic/draw-protocol-and-fault-log.txt).
- Normal responsive layout: [1000×700](ux-evidence/workbench-round41-fault-critic/normal-1000x700.png) and [1256×756](ux-evidence/workbench-round41-fault-critic/normal-1256x756-settled-crop.png).

## Root visual-review follow-up

After this independent review, root's inspection of the error captures found
that the bottom diagnostic banner covered the orientation widget's lower snap
controls. The critic's original observation above stands; the critic did not
identify this overlap during the live pass. The implementation moved the
diagnostic below the top-left viewport badge. Round 42's independent Wayland
retest verified the placement at both 1000×700 and 1256×756; see the [Round 42
placement report](ux-review-workbench-round42-error-placement-critic.md) and
[backlog item 2](backlog.md).
