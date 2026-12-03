# Wayland text selection follow-up — 2026-12-03

With the `SetTextSelection` handler enabled in the project name and path
fields, the native Hyprland/AT-SPI check returned the requested selection after
the UI processed each action:

| Workbench size | AT-SPI `Text.SetSelection` | `Text.GetSelection` | Caret offset |
| --- | --- | --- | --- |
| 1000×700 | `(2, 7)` returned `true` | `(2, 7)` | `7` |
| 1256×756 | `(4, 9)` returned `true` | `(4, 9)` | `9` |

Both checks read `48 V discharge bench` before and after the action. The app
was returned to its original tiled layout, the caret was reset to offset 0,
and the app was closed without saving. AT-SPI was restored to disabled, and no
`electrocad.json` was present afterward. This verifies the AT-SPI selection
round trip on the project name field; it does not verify Orca speech or
physical-keyboard editing.

A separate path-field attempt read `electrocad.json` and `Text.SetSelection`
returned `true`, but after resizing the window the old AT-SPI object path became
unknown before `GetSelection` could confirm the result; the refreshed tree no
longer exposed that field. The path-field round trip therefore remains
unverified live.
