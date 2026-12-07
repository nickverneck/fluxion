# Independent native Wayland critique: compact overflow cues

## Candidate and setup

Reviewed `codex/p2-47-compact-overflow` at source commit `83c17c5139b1c95751d4014cc4bd7d955639b9a8`. The candidate's Release executable was rebuilt successfully with the branch's existing incremental target after the last UI source change; it was launched natively on Wayland, not XWayland. Binary SHA-256: `0983b8d23c71239cf6e65581c1c15af8cc49586d6525df8ab1c2be8e31ff0487`.

The session was Hyprland 0.57.2 on `HDMI-A-1` at 3840×2160, 30 Hz, scale 1. The Workbench was isolated on workspace 3 and resized to exact client sizes 1000×700 and 1256×756. Project status stayed `NEW PROJECT`; simulation stayed `Ready` with one fixed step. I did not save a project or run a simulation.

All interaction in this review was injected: clicks and key shortcuts were sent through Hyprland's compositor API, and wheel events came from a temporary virtual uinput device (`REL_WHEEL` / `REL_WHEEL_HI_RES`). I did not use a physical wheel or keyboard. The app remained a native Wayland client (`xwayland: false`).

## Results

| Check | 1000×700 | 1256×756 |
|---|---|---|
| Hierarchy cue | `↓ More` clearly signals hidden roles; it changes direction as the list scrolls. | Same cue remains clear; the initial view shows the third row clipped. |
| All four roles | Pointer selection and keyboard Up/Down reached Battery, Outbound wire, Return wire, and Load. Keyboard selection revealed the selected row. | Keyboard Up/Down traversed Battery → Outbound → Return → Load and back; each selected row was visible. Pointer scrolling also moved the list. |
| Wire Properties | After one Properties scroll step, Material, AWG 12, and Apply were all visible. Keyboard focus/Space also moved the panel. | Material, AWG 12, and Apply were visible; keyboard and wheel scrolling moved the panel while the selected wire title stayed pinned. |
| Same-value Apply | Applying AWG 12 produced a pixel-identical capture. | Applying AWG 12 produced a pixel-identical capture. |

The selected row stays in view when selection changes through keyboard navigation. Manual hierarchy scrolling is independent of selection and can scroll the currently selected row partly out of view; moving selection by keyboard reveals it again. At 1256×756 a high-resolution wheel tick over the hierarchy scrolled the rows, and a wheel tick over Properties moved its contents by about 64 px. The first 1256 hierarchy wheel attempt landed above the rows and did not scroll; the corrected pointer position over a row did.

### Cue judgment by size

The hierarchy's text cue is discoverable at both sizes. The Properties cue is easy to understand at 1256×756 because the selected title is followed by a directional marker and the word `Scroll`, beside separate Up/Down buttons.

At 1000×700, the `Scroll` word is omitted. Only a small direction glyph beside the selected title and icon-only Up/Down buttons remain. The glyph is visible on inspection, but I judge this compact presentation too weak for reliable first-time discovery: the buttons do not explain that more property content is clipped. Keep P2 #47 open for a compact text cue that fits the existing panel height and preserves the title and selected property.

### Assistive technology and limits

The duplicate Properties direction announcement raised by source review could not be checked live. `pyatspi` was unavailable, and direct gdbus inspection of the application timed out. Therefore the screen-reader announcement count is **unverified**; the visual cue does not establish what is spoken. Physical-device input and high-DPI behavior are also unverified.

## Restoration and evidence

The Workbench client was closed. Workspace 1 is active again with only the original Ghostty client; cursor position is restored to `(493, 491)`. The monitor remains 3840×2160@30, scale 1, and Hyprland reports no config errors. Both Hyprland config hashes match the pre-review snapshots. Before/after monitor, client, workspace, active-window, and cursor snapshots are in `compact-overflow-cues/wayland/`; their JSON comparisons differ only by a trailing newline. The camera viewport crop before and after the attempted Fit-scene key activation was pixel-identical. The post-restoration screen crop omits Ghostty's upper terminal lines because they contained a live Codex resume token; the Hyprland snapshots establish the restored desktop state.

Representative captures: [1000×700 initial](wayland/1000-initial.png), [1000×700 wire controls](wayland/1000-properties-down1.png), [1000×700 keyboard row reveal](wayland/1000-keyboard-up3.png), [1256×756 initial](wayland/1256-initial.png), [1256×756 Load selected](wayland/1256-key-down-load.png), [1256×756 keyboard Properties scroll](wayland/1256-keyboard-properties-scroll-confirmed.png), [1256×756 same-value Apply](wayland/1256-apply-review.png), and [post-restoration crop](wayland/desktop-after-restoration-safe-crop.png). Image and system-state evidence hashes are recorded in [wayland-evidence.sha256](wayland/wayland-evidence.sha256). The candidate executable hash at review time was `0983b8d23c71239cf6e65581c1c15af8cc49586d6525df8ab1c2be8e31ff0487`; the temporary build artifact was later overwritten when the refinement review reused that target, so the original executable is not retained for rehashing.

The initial native Wayland traversal task is complete. The compact Properties cue follow-up was subsequently implemented and reviewed; the final result is recorded in the [refinement report](refinement-wayland/report.md).
