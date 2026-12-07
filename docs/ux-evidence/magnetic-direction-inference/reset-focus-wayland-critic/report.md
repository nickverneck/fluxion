# Native Wayland reset focus retest

## Result

**P2 #51 passes on the current working tree.** At both tested window sizes, activating “Use directions inferred from declared terminal attachments” clears both manual overrides, restores the attachment-derived choices, removes the reset button, and transfers focus to the selected Outbound Along radio. The radio has AT-SPI `focused`, `selected`, `showing`, and `visible` states. Both post-reset screenshots show its teal focus outline.

## Setup

- Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160, scale 1.
- Workbench built from the current checkout and launched as a temporary floating client at 1000×700, then resized to 1256×756.
- Disposable `complete-fixture-v5.json`: a 48 V battery, two copper AWG 12 conductors, 24 Ω load, and all four declared route endpoint attachments (battery positive to Load A; battery negative to Load B). Inferred choices were Outbound Along and Return Against.
- Simulation ran to 5 s and produced five reports. The field probe at (0.5, 0.025, 1.0) m returned finite values.
- Accessibility preference and AT-SPI bus were enabled temporarily for tree capture. Screen-reader preference stayed disabled. All were restored after the test.

## Interaction results

| Client size | Before activation | Activation | After activation |
|---|---|---|---|
| 1000×700 | Tab focused reset button at AT-SPI extent `[185,330,584,31]` | Space; separately, AT-SPI Click | Reset button absent; Outbound Along and Return Against selected; focus on selected Outbound Along radio at `[185,293,54,31]` |
| 1256×756 | Tab focused reset button at AT-SPI extent `[253,330,694,31]` | Enter; separately, AT-SPI Click | Reset button absent; Outbound Along and Return Against selected; focus on selected Outbound Along radio at `[253,293,54,31]` |

Before each activation, the test selected Outbound Against and Return Along. Each post-reset AT-SPI snapshot records `focused=true`, `selected=true`, `showing=true`, and `visible=true` on Outbound Along. The screenshots show the visible focus indicator.

## Evidence

- `reset-focused-1000.json` and `reset-focused-1000.png`; `inferred-after-space-1000.json` and `inferred-after-space-1000.png`.
- `both-manual-before-atspi-1000.json` and `both-manual-before-atspi-1000.png`; `inferred-after-atspi-1000.json` and `inferred-after-atspi-1000.png`.
- `reset-focused-1256.json` and `reset-focused-1256.png`; `inferred-after-enter-1256.json` and `inferred-after-enter-1256.png`.
- `both-manual-before-atspi-1256.json` and `both-manual-before-atspi-1256.png`; `inferred-after-atspi-1256.json` and `inferred-after-atspi-1256.png`.
- `input-log.jsonl` records compositor-dispatched keys and AT-SPI action calls. `complete-fixture-v5.json` is the disposable fixture used.

## Restoration and scope

`cleanup-validation.txt` records an exact equality pass between the stable post-cleanup capture and the pre-test state for session variables, Hyprland version, monitor, workspace, clients, cursor, accessibility preferences, AT-SPI status, and the Hyprland config SHA-256. Only the original Ghostty client remains. No source, backlog, or user project was changed or saved.

The cleanup helper's first close attempt reported that this Hyprland Lua environment has no `closewindow` dispatcher; its PID-checked SIGTERM fallback closed only the temporary Workbench client, and exact state comparison passed. Keyboard input was dispatched through Hyprland, not a physical keyboard. Project replacement and pointer activation were not separately exercised; the required keyboard and AT-SPI activation paths were tested at both sizes.
