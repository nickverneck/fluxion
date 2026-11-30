# Library card focus visibility — native Wayland review

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1 and 30 Hz<br>
**Workbench size:** 1000×700 client area<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Rebuilt and launched the workbench on workspace 3 using `prototypes/workbench-ui/run.sh`.
- Confirmed the test process used `WAYLAND_DISPLAY=wayland-1` and was native Wayland.
- The Hyprland shortcut had to be invoked through `hyprctl eval 'hl.dispatch(hl.dsp.send_shortcut(...))'`; the `wtype` and `ydotool` helpers are not installed.
- Started with the built-in example. No project was opened or saved, and no `electrocad.json` was created.
- The clipboard was empty and no Copy refs action was activated in this pass.

## Result

- **P1 #30 is not complete.** Keyboard traversal selected the Library tab and moved through its catalog. The Resistive-load card came fully into view, but the Load role control had no visible cyan focus outline in the delayed capture. Neighboring Tab states did not establish an unambiguous visible Load focus ring, so this is a non-pass and should not close the item. See [Load card after traversal](ux-evidence/library-focus-scroll-wayland-card/compact-library-tab-step-05.png) and its [detail crop](ux-evidence/library-focus-scroll-wayland-card/compact-library-tab-step-05-detail.png).
- Focus navigation on the Design side was visible: the [Outbound row](ux-evidence/library-focus-scroll-wayland-card/compact-eval-tab-01.png) and [Battery row](ux-evidence/library-focus-scroll-wayland-card/compact-shift-tab-01.png) showed keyboard focus. The [Library tab](ux-evidence/library-focus-scroll-wayland-card/compact-shift-tab-02.png) could be selected with Return.
- This pass did not repeat Copy refs or pointer activation. The prior follow-up at both compact and wide sizes verified one-line copy status, matching clipboard content, and no pointer-driven scroll jump; see [focus-scroll follow-up](ux-review-library-focus-scroll-wayland-followup.md).

## Cleanup and limits

The test workbench was closed. Hyprland was returned to workspace 2; the existing clients on workspaces 1 and 2 remained present, and the clipboard remained empty. No pointer injection was available in this session. This review covers only scale 1 and does not complete P1 #11 screen-reader or broader accessibility validation.
