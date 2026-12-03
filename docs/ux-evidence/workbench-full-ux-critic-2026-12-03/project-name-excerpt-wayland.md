# Project Name excerpt — native Wayland validation

Date: 2026-12-03 (America/New_York)  
Environment: Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160, scale 1.

## Result

The compact Project Name editor now shows an explicit ellipsis within its field, keeps the full value available through AT-SPI, and reveals context around a focused caret. The full value fits in the wider layout. The value remained `48 V discharge bench` throughout; the project was not saved.

| Window size | Check | Result |
| --- | --- | --- |
| 1000×700 | Unfocused field | The field visibly shows `48 V dischar…`; the ellipsis and text remain inside the field without overlap. See [compact unfocused](30-project-name-compact-unfocused-1000x700.png). |
| 1000×700 | Focused at End | The field shows the trailing context `…arge bench` with the caret at the end (AT-SPI offset 20). See [compact caret at End](31-project-name-compact-focused-end-1000x700.png). |
| 1000×700 | Interior caret | Generated Home followed by ten spaced Right key events placed the caret at AT-SPI offset 10. The display keeps the leading and trailing context around the caret; the full accessible text remained unchanged. See [compact interior caret](32-project-name-compact-focused-interior-1000x700.png). |
| 1256×756 | Unfocused field | The full `48 V discharge bench` value fits inside the field. AT-SPI reported the entry unfocused and returned the same exact text. See [wide unfocused](33-project-name-wide-unfocused-1256x756.png). |

The compact and wide AT-SPI checks read `Text.get_text(0, -1)` as exactly `48 V discharge bench` (20 characters). The compact End and interior states also retained that string. No name edits, save actions, or project-file writes were made.

## Method and limits

AT-SPI was enabled temporarily to read the entry and caret state. Focus/caret movement used AT-SPI focus plus generated Hyprland keyboard events. These observations do not establish physical keyboard, pointer, touchscreen, or audible screen-reader behavior.

## Cleanup

The app process was closed without saving. Restored accessibility state to its recorded baseline: AT-SPI `IsEnabled=false`, GNOME `toolkit-accessibility=true`, and `screen-reader-enabled=false`. Ghostty returned to `[22,22]`, 3796×2116 on the original monitor.
