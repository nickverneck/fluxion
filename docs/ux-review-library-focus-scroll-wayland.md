# Library keyboard focus reveal — native Wayland UX review

**Date:** 2026-11-29<br>
**Compositor:** Hyprland 0.57.2<br>
**Display:** HDMI-A-1, 3840×2160 at scale 1, 30 Hz<br>
**Workbench sizes:** 1000×700 and 1600×1000 px<br>
**Surface:** native Wayland (`xwayland=false`)

## Setup

- Launched the workbench on workspace 3. Existing windows on workspaces 1 and 2 remained in place.
- The test build included the focus-scroll implementation but predated the shorter Copy refs status string in the working tree.
- Used the built-in example project only. No project was opened, edited, or saved; no `electrocad.json` was created.
- Clipboard began empty. Copy refs was exercised, its result was inspected, and the clipboard was cleared back to empty.

## Results

- **Compact keyboard path:** At 1000×700, focus moved through the Library role links and material actions. Copper `Copy refs` scrolled into view with a visible focus outline. `Return` copied the profile text; `wl-paste` showed the Copper profile name and stable ID. The green status message appeared while focus stayed on the Copy refs button. `Shift+Tab` returned to the adjacent Full details action with a visible ring. See [Copy refs focused](ux-evidence/library-focus-scroll-wayland/compact-tab-library-copper-copy-focused.png), [status after activation](ux-evidence/library-focus-scroll-wayland/compact-copy-refs-status.png), and [reverse traversal](ux-evidence/library-focus-scroll-wayland/compact-copy-shift-tab.png).
- **Intermediate role-link visibility needs confirmation:** One capture after Tab moved focus to the Resistive-load `Load` role showed only the top focus border at the bottom edge of the scroll viewport; the label was clipped. Subsequent Copper profile actions scrolled into view. I did not take a delayed second capture of the Load stop before resizing, so that single result is inconclusive. See [Load role focus](ux-evidence/library-focus-scroll-wayland/compact-tab-library-load-role.png).
- **Compact status layout:** The built version rendered “Copied references for Copper IACS / standard annealed conductor” over several lines. The Copy refs focus stayed visible, but the message consumed vertical space. The working tree has since shortened this string; this live pass did not rebuild and verify that change.
- **Compact pointer behavior:** Clicking the visible Copper Copy refs action left the sidebar on the same Copper card and refreshed the status without jumping back to the top. See [pointer hover](ux-evidence/library-focus-scroll-wayland/compact-pointer-hover-copy.png) and [pointer result](ux-evidence/library-focus-scroll-wayland/compact-pointer-copy-result.png).
- **Wide keyboard and pointer behavior:** At 1600×1000, Tab/Shift+Tab moved between the visible Aluminum profile actions with the focus ring on the active control. Clicking the visible Copy refs action refreshed status to the Aluminum profile and kept the same scroll position. The long status still wrapped in this pre-shortening build. See [wide focus](ux-evidence/library-focus-scroll-wayland/wide-copy-refs-focused.png), [pointer hover](ux-evidence/library-focus-scroll-wayland/wide-pointer-hover-copy.png), and [pointer result](ux-evidence/library-focus-scroll-wayland/wide-pointer-copy-result.png).
- **Navigation pace:** Tab advanced one focus stop at a time. Scroll position adjusted as content stopped fitting in the panel; focus remained visible on the Copy refs targets at both sizes. The clipped Load capture above remains the exception to verify.

## Follow-up

Keep P1 #30 open. Rebuild the shortened status string and recheck its height at both sizes. Repeat the compact Load-role focus capture after the next frame to confirm the focused role is fully visible. This pass confirms Copy refs reveal, status feedback, and pointer no-jump behavior; it does not complete broader P1 #11 accessibility validation.

## Cleanup and limits

The test app was closed. Hyprland returned to workspace 2 and scale 1; the original four clients on workspaces 1 and 2 remained at their original positions and sizes. The clipboard was cleared to empty. This pass covered one native Wayland session and one monitor scale; screen-reader output and high-DPI transitions were not tested.

## Evidence

- [Compact baseline](ux-evidence/library-focus-scroll-wayland/compact-baseline.png)
- [Compact first hierarchy Tab](ux-evidence/library-focus-scroll-wayland/compact-tab-one.png)
- [Library selected with Right](ux-evidence/library-focus-scroll-wayland/compact-right-key-library.png)
- [First Library role](ux-evidence/library-focus-scroll-wayland/compact-tab-library-first-role.png)
- [Outbound role](ux-evidence/library-focus-scroll-wayland/compact-tab-library-outbound-role.png)
- [Return role](ux-evidence/library-focus-scroll-wayland/compact-tab-library-return-role.png)
- [Resistive-load role, inconclusive clipping](ux-evidence/library-focus-scroll-wayland/compact-tab-library-load-role.png)
- [Copper details action](ux-evidence/library-focus-scroll-wayland/compact-tab-library-copper-details.png)
- [Copper Copy refs focused](ux-evidence/library-focus-scroll-wayland/compact-tab-library-copper-copy-focused.png)
- [Copy refs activated before the status settled](ux-evidence/library-focus-scroll-wayland/compact-copy-refs-activated.png)
- [Copper status](ux-evidence/library-focus-scroll-wayland/compact-copy-refs-status.png)
- [Shift+Tab from Copy refs](ux-evidence/library-focus-scroll-wayland/compact-copy-shift-tab.png)
- [Pointer hover and click, compact](ux-evidence/library-focus-scroll-wayland/compact-pointer-hover-copy.png), [result](ux-evidence/library-focus-scroll-wayland/compact-pointer-copy-result.png)
- [Wide layout before keyboard traversal](ux-evidence/library-focus-scroll-wayland/wide-before-tab.png)
- [Wide Tab after Copy refs](ux-evidence/library-focus-scroll-wayland/wide-tab-after-copy.png)
- [Wide Shift+Tab](ux-evidence/library-focus-scroll-wayland/wide-shift-tab-copper.png)
- [Wide Copy refs focused](ux-evidence/library-focus-scroll-wayland/wide-copy-refs-focused.png)
- [Pointer hover and click, wide](ux-evidence/library-focus-scroll-wayland/wide-pointer-hover-copy.png), [result](ux-evidence/library-focus-scroll-wayland/wide-pointer-copy-result.png)
