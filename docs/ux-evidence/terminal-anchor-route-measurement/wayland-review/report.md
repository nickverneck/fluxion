# Saved terminal-anchor measurement — native Wayland review

## Scope and setup

Reviewed the real Workbench under Hyprland 0.57.2 on native Wayland (`xwayland=false`) using the saved four-anchor fixture. The ordered saved anchors are Battery positive, Battery negative, Load A, and Load B. The route endpoint measurement feature source is independently approved in [source-review.md](../source-review.md).

The Workbench was inspected at 1000×700 and 1256×756. The measurement target is the selected Outbound P1 at `(0, 0, 0) m`; Battery positive is `(0.12, 0.05, 0) m`. Screenshots and accessibility snapshots are fresh captures from this review.

## Findings

- Battery positive measured `0.13 m` (`13 cm`) at both sizes. Switching targets cleared the previous result before a new measurement. Load A updated to `2.2360679774997898 m`; Load B updated to `0.30413812651491096 m`. The result and the visible `Distance can't prove contact/connectivity.` caveat fit without scrolling at both sizes; see [compact result](measured-battery-positive-1000.png) and [wide result](measured-battery-positive-1256.png).
- The selector's accessible name identifies its current saved terminal, and its description exposes the stored SI coordinates and says the anchor does not imply contact or electrical connectivity. The result status includes full-precision f64 SI values and target identity. The Measure button description reflects the current source and target.
- A V5 fixture with no terminal locations shows a clear unavailable state at both sizes: [compact](no-anchor-compact-unavailable.png), [wide](no-anchor-measure-unavailable-1256.png). It does not infer anchors. In the wide no-anchor fixture, same-route P1→P1 remained usable (`0 m` chord and centerline), cross-route P1→P1 remained usable (`0.05 m` straight-line separation), and manual XYZ `(3,4,12) m` remained usable (`13 m`). Each result retained its appropriate caveat. The target selector also remains available in the compact view when anchors are absent.
- Properties-panel scrolling/reachability at 1256×756 was exercised with a compositor-injected wheel event. The viewport crop before/after is pixel-identical; a fresh capture is [after-properties-wheel-down.png](after-properties-wheel-down.png). The result was already visible before scrolling.
- Target cycling did not change project, saved route geometry, run status, or simulation metrics. The structured comparison between Battery positive and Load B shows no unrelated state changes: [state-comparison.json](state-comparison.json). No Save, Run, or Single Step action was invoked.

## Verified keyboard defect — P2 #57

One Space input advances the terminal selector twice and skips Battery negative. This reproduced independently in two injection paths at each window size: one Hyprland `send_shortcut Space`, and one explicit Space key-down/up pair, each starting from a captured Battery-positive selector state. Every after-snapshot landed on Load A. Pointer activation advances one saved anchor, so pointer and keyboard behavior differ. Exact before/after snapshots are indexed in [keyboard-injection-record.json](keyboard-injection-record.json). The issue is filed in [docs/backlog.md](../../../backlog.md) as P2 #57; implementation was not changed.

## Limits and restoration

Pointer, keyboard, and wheel inputs were injected by Hyprland; no physical keyboard, mouse, or trackpad was used. AT-SPI names, values, roles, focus state, and descriptions were inspected, but Orca speech could not be tested. Enter activation was unreliable through this native injection path; Tab traversal was inspected, and TestPlatform has separate Enter/Tab coverage. No screen-reader announcements are claimed.

Restoration checks passed for workspace 2, the original focused Chrome process/window, the baseline two-client set, workspaces 1/2, cursor `(353,294)`, input devices, config-error list, empty clipboard, and disabled toolkit accessibility, screen-reader preference, and AT-SPI bus. The temporary Workbench is closed. See [restoration-check.json](restoration-check.json). The stored baseline Hyprland digest has no file-path metadata and differs from the current `~/.config/hypr/hyprland.conf` digest; the critic did not write a Hyprland configuration file, but that digest comparison remains unverified.
