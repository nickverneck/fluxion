# Project name and path keyboard retest — 2026-12-03

## Setup

Ran the current workbench with `./prototypes/workbench-ui/run.sh` in Hyprland
0.57.2 on native Wayland (`xwayland=false`). The floating client was exactly
1000×700 and 1256×756. AT-SPI was temporarily enabled; the Path field was
revealed through its `Show project path` action. Each size pass used fresh
AT-SPI lookups after resize. No AT-SPI `Value.SetValue` call was used.

## Results

`Text.SetSelection` returned true for both fields at both sizes. At 1000×700,
the Project name selection `(0,1)` read back as `(0,1)` with caret 1; Path
selection `(2,8)` settled to `(2,8)` with caret 8. Its first immediate read
still showed the previous `(1,5)` selection. At 1256×756, Project name
`(1,5)` and Path `(2,8)` both settled to the requested ranges with matching
caret endpoints within 250 ms. Their first immediate reads returned no range
while retaining the preceding caret, so the selection update is asynchronous
in the live adapter.

Hyprland `send_shortcut` key events replaced each field's selected contents.
Sending `x` changed the Project name from `48 V discharge bench` to `x`.
Full ASCII replacements then produced these visible drafts and matching
`Text.GetText` values:

| Client size | Project name | Path |
| --- | --- | --- |
| 1000×700 | `nameascii` | `pathascii` |
| 1256×756 | `wideascii` | `widepath` |

The app displayed its Unsaved Changes status. Neither draft was saved.

Unicode injection was not successful. `key="eacute"` and `key="U00E9"` each
returned `send_shortcut: key not found`. A literal `key="é"` returned `ok`,
but `Text.GetText` remained `nameascii`. The tested route therefore confirms
ASCII replacement only; it does not establish Unicode editing.

## Captures and cleanup

- [1000×700 before edits](keyboard-live/00-start-1000x700.png)
- [1000×700 ASCII draft updates](keyboard-live/02-ascii-edit-1000x700.png)
- [Unicode key-name rejection](keyboard-live/03-unicode-eacute-1000x700.png)
- [Literal Unicode key attempt, text unchanged](keyboard-live/04-unicode-raw-1000x700.png)
- [1256×756 after resize](keyboard-live/05-start-1256x756.png)
- [1256×756 ASCII draft updates](keyboard-live/06-ascii-edit-1256x756.png)

Closed the workbench without saving. Hyprland returned to its original single
tiled Ghostty window; AT-SPI `IsEnabled` read back as `false`. No
`electrocad.json` existed before or after the check. This used compositor
keyboard-event injection and AT-SPI; Orca speech and physical-keyboard input
were not tested.
