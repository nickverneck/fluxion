# Workbench command palette UX review — native Wayland round 2

## Scope and environment

This was a targeted follow-up to native Wayland round 1 for command-palette P1 #28. It used a separate ElectroCAD instance on Hyprland 0.57.2, workspace 3, with `DISPLAY` unset. The temporary client was native Wayland (`xwayland=false`) at 1000×700 on HDMI-A-1 at scale 1. The test did not edit source or save project data.

The purpose was to verify command execution with a real Return key event, pointer activation of the Commands header button, no-match feedback, and try a bounded keyboard-focus path for the header and a palette interaction during a running simulation.

## Results

- **Return dispatch passed.** With the camera snapped to +X and `reset` filtered/selected in the palette, a Hyprland `send_shortcut` using key `RETURN` closed the palette and visibly restored the default camera view. This confirms command execution, not just palette dismissal. The `ENTER` key name did not dispatch in this setup. See [before](ux-evidence/command-palette-round2/reset-before-enter.png) and [after Return](ux-evidence/command-palette-round2/reset-after-return-shortcut.png).
- **Commands header pointer activation passed.** Hyprland cursor movement and a synthetic primary-button event opened the palette from the Commands header. The same route activated the +X camera snap. See [header activation](ux-evidence/command-palette-round2/header-button-pointer.png) and [camera pointer check](ux-evidence/command-palette-round2/after-pointer-test.png).
- **No-match feedback passed.** Filtering for `zzz` displayed “No matching commands.” See [no-match state](ux-evidence/command-palette-round2/no-match.png).
- **Commands header keyboard activation remains unverified.** The bounded Tab attempts did not reliably reach or visibly identify the Commands header stop. Fifty-three Tabs from the attempted hierarchy start outlined the Outbound wire row; after opening and dismissing the palette, 54 Tabs outlined Battery. The focus sequence did not match the expected header stop consistently, so Space/Return activation of that header control is not claimed. Captures: [after 53 Tabs](ux-evidence/command-palette-round2/header-focus-after-53-tabs.png) and [after the reset attempt](ux-evidence/command-palette-round2/header-focus-after-reset-54-tabs.png).
- **Active-worker palette availability remains unverified.** A Run Until request for 1,000,000,000 s reached the model’s battery SOC cutoff at 34,344.323 s (34,345 reports) before a palette could be captured during active execution. A subsequent Cancel left a visible “Canceled at = 34344.323 s · session discarded” status with the cutoff event and 5% SOC. No project data was saved. See [final cancellation/result state](ux-evidence/command-palette-round2/after-cancel-attempt.png). This check does not establish which commands are available while a worker is actively running.

## Evidence inventory

All images are under [`docs/ux-evidence/command-palette-round2`](ux-evidence/command-palette-round2/). The directory also contains setup, filtering, and focus-navigation captures from the bounded checks. `palette-after-run-start.png` records command availability after a completed one-hour run, not during active execution; it should not be used as evidence for active-worker behavior.

## Limits

This review covers one Hyprland/Wayland session, one monitor scale, and one 1000×700 client size. It does not verify screen-reader output, high-DPI behavior, or active-run command reasons. The focus sequence observed in this session does not prove a keyboard accessibility defect; the Commands header’s keyboard activation simply remains unverified.
