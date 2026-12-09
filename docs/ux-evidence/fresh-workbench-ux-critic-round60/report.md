# Fresh Workbench UX review — round 60

## Scope and result

Reviewed release build `cf8551735dd5d9ad91f7cdfb801750a9add093bf` on native Hyprland Wayland at **1000×700** and **1256×756**, across Viewport and Results. The all-anchors V5 fixture was opened read-only and never saved. I found one actionable compact-layout issue. Route measurement, Results navigation, energy display, and accessible names behaved as expected.

Key captures: [initial 1000×700](initial-1000x700.png), [loaded fixture](fixture-loaded-1000x700.png), [1256×756 Viewport](viewport-outbound-1256x756.png), and [1256×756 Results plots](results-home-1256x756.png).

## Finding

### P2 — Component hierarchy row is clipped at 1000×700 when the project path is shown

**Reproduction:** Launch at 1000×700, open the supplied fixture, then activate **Scroll hierarchy downward** once. The hierarchy viewport measures 38 px high while a component row is 60 px high; the Outbound wire title is visible, but its second line is cut off by the fixed lower banner. See [hierarchy-scrolled-1000x700.png](hierarchy-scrolled-1000x700.png) and its [AT-SPI snapshot](hierarchy-scrolled-1000x700.json).

**Backlog task:** Preserve enough vertical room for a complete hierarchy row at 1000×700 while the project path is expanded. If the compact layout needs to reclaim space, collapse the path field after a successful open.

**Acceptance:** At 1000×700 with a project loaded and its path shown, the hierarchy viewport is at least one full row tall. Scrolling can bring each of the four component roles fully above the fixed banner and footer. Retain the current wider-layout behavior at 1256×756.

## Checks and environment notes

- Selecting Outbound exposed the route summary, read-only SI measurement query/result, caveat, **Inspect**, and point controls. Same-route P1→P1 reported zero chord/path distance; [Outbound P2→Return P1](other-route-measure-1000x700.png) reported `2.0006249023742555 m` and explicitly said geometric separation does not imply physical contact or electrical connectivity. See [route properties](outbound-properties-1000x700.png), [Inspect](inspect-route-1000x700.png), and [point controls](point-controls-1000x700.png). The route-point Next control had a visible focus outline.
- For the Enter check, Hyprland `send_shortcut(enter)` left P1 selected ([capture](point-next-key-1000x700.png)). A short-lived `evdev.UInput` `KEY_ENTER` with the same `Next point after 1 of 3` control focused advanced P1→P2. The no-op was a shortcut-injection limitation, not a product defect. See [focused control](next-focused-uinput-p1-1256x756.png), [after Enter](next-enter-uinput-p1-1256x756.png), and [keyboard event log](keyboard-events.jsonl).
- A one-hour run retained 3,600 reports ([Results overview](run-hour-complete-1000x700.png)). Previous selected sample 3599 while the final dashboard and cumulative energy ledger remained scoped to 3600 s ([sample navigation](previous-sample-1000x700.png)). Switching the ledger display to Wh converted cumulative values ([Wh ledger](ledger-wh-1000x700.png)); residual tolerance controls and assessment stayed in joules ([tolerance](tolerance-1000x700.png)). [Home](results-home-1256x756.png) and [End](results-end-1256x756.png) reached plots/ledger when sent through evdev while the Results scroll control was focused; [scrolling to residual/tolerance](results-bottom-1256x756.png) worked with the Results buttons.
- The GTK file portal occupied 1891×2116 on the 3840×2160 output. This is an external picker/window-size condition, not a Workbench finding; the fixture was still opened successfully. See [portal capture](open-file-dialog-screen.png).
- The app session had exited before cleanup; no error or save prompt was captured. This is an unclassified session exit, not evidence of a UI crash.

## Restoration and evidence

Workspace 4, HDMI-A-1 at 3840×2160, cursor position 3839,1080, the pre-existing Ghostty and Chrome clients, and baseline accessibility settings were restored. The Hyprland config checksum and fixture hash match their initial values. No project save occurred. See [cleanup summary](cleanup-summary.txt), [restoration comparison](restoration-verification.json), before/after compositor and accessibility captures, and [SHA256SUMS](SHA256SUMS).
