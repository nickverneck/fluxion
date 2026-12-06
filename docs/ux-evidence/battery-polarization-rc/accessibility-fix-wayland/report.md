# Battery polarization accessibility fix — native Wayland review

## Setup

Reviewed the rebuilt Workbench on Hyprland 0.57.2, native Wayland
(`xwayland=false`), HDMI-A-1 at 3840×2160 and scale 1. The floating client was
checked at 1000×700 and 1256×756. AT-SPI `IsEnabled` and toolkit accessibility
were temporarily enabled; the screen reader stayed off.

Opened disposable Project V6 files with the polarization branch active
(`Rp = 0.2 Ω`, `Cp = 30 F`) and disabled. No design fields were edited or
saved. No simulation ran: each project stayed in its opened/saved state,
Run # remained empty, and result metrics remained unavailable.

## Results

| Check | Result |
|---|---|
| Active branch AT-SPI content | At both sizes, `Polarization RC` exposes a named AT-SPI panel with the description “Active. Polarization resistance Rp = 0.2 ohms; polarization capacitance Cp = 30 farads. Initial polarization voltage Vp(0) = 0 volts...” The description also says flat nominal OCV and discharge-only operation with one optional RC branch. |
| Disabled branch AT-SPI content | At both sizes, the named panel says “Disabled; no polarization branch is included.” It states the conditional `Vp(0) = 0 volts` initial condition and the active model limits. |
| Model limits AT-SPI content | At both sizes, `Battery model limits` exposes flat nominal OCV, discharge-only operation, one optional Thevenin branch, and explicit exclusions for charging, current reversal, SOC-dependent OCV, and electrochemical cell behavior. |
| Focus order | All four state/size snapshots report both summary nodes as `focusable=false`. A generated Shift+Tab from the Battery capacity entry focused `Single Step`; Tab returned to the capacity entry at both sizes. Neither summary row received focus. |
| Visible layout | Active Rp/Cp and model-limit text are readable at both sizes. At 1256×756 both rows wrap onto two lines without clipping or overlap. Disabled wording and limits fit at both sizes. The summary rows remain read-only. |
| Design and simulation state | Both projects remained marked `Saved`; no run or result was created. The active fixture hash before and after is identical (`274c585594757550b895451e796eee6dcb00e502bde3c90d8310705963617c42`). No save action was used. |

GPUI's AccessKit `Group` role appears as an AT-SPI `panel` node in this live
bridge. The names and descriptions are present, and both nodes lack the
Focusable state, so they are inspectable without becoming sequential Tab
stops.

This review verifies the live accessibility tree and presentation, not Orca
speech or physical keyboard behavior. The keyboard input used Hyprland's
synthetic `send_shortcut` path.

## Evidence

- [Active branch, 1000×700](active-1000.png) · [AT-SPI snapshot](active-1000.json)
- [Active branch, 1256×756](active-1256.png) · [AT-SPI snapshot](active-1256.json)
- [Disabled branch, 1000×700](disabled-1000.png) · [AT-SPI snapshot](disabled-1000.json)
- [Disabled branch, 1256×756](disabled-1256.png) · [AT-SPI snapshot](disabled-1256.json)
- [Project hash before](active-project-hash-before.txt) · [Hashes after review](project-hashes-after.txt)
- [Synthetic input log](input-log.jsonl)

## Cleanup

Closed the Workbench without saving, restored `org.a11y.Status.IsEnabled=false`
and `toolkit-accessibility=false`, and removed the temporary projects. The
active workspace returned to the original tiled Ghostty window at
`[22, 22]`, size `3796×2116`; the monitor remained at 3840×2160, scale 1. Before
and after snapshots are in this directory.
