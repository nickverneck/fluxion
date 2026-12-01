# Width-aware project feedback — native Wayland and AT-SPI review

## Environment and build

- Rebuilt `electrocad-workbench-prototype` from the current source with `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml --bin electrocad-workbench-prototype`; build passed.
- Ran the binary natively under the current Hyprland session (`xwayland=false`) on workspace 4, with the saved fixture at `/tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json`.
- Tested client sizes 1000×700 and 1256×756. The app was returned to 1000×700 at `[1420,730]` after review.
- Temporarily set `org.a11y.Status.IsEnabled=true` to inspect the AccessKit AT-SPI adapter and event stream; restored it to `false` and confirmed the value after the checks.

## Project feedback at both sizes

| Client size | Missing path | Visible feedback |
|---|---|---|
| 1000×700 | `missing-design.json` | `Open failed · missing-d…`; the width-aware ellipsis is visible at the right edge of the feedback row. |
| 1000×700 | `no-such-electrocad-round44-project-with-a-long-name.json` | `Open failed · no-such-e…`; the line ends with a visible ellipsis instead of clipping mid-string. |
| 1256×756 | `missing-design.json` | `Open failed · missing-design.json`, fully visible. |
| 1256×756 | `no-such-electrocad-round44-project-with-a-long-name.json` | `Open failed · no-such-electrocad-…`, visibly ellipsized at the panel edge. |

In every case, the feedback is compact visually while the status accessible name retains the complete underlying error. For the long-path case, AT-SPI exposed the status node as role `status bar` with the full name:

`Could not read no-such-electrocad-round44-project-with-a-long-name.json: No such file or directory (os error 2)`

## Live announcement

A D-Bus monitor on the AT-SPI bus captured an `org.a11y.atspi.Event.Object::Announcement` for the long missing-file error. Its `detail1` was `1` (polite), and the announcement payload contained the complete error string shown above. Opening the saved fixture also emitted a polite announcement with `Opened electrocad.json`.

No Orca or other speech engine was available, so this verifies the exported status and polite event, not spoken output.

## Saved route-point context

After reopening the saved fixture, I selected Outbound wire and navigated to point 70. At 1256×756 the UI showed the saved P70 summary. The AT-SPI tree exposed:

- Status: `Saved · Outbound · P70/70`, with description stating SI coordinates `x 69, y 0, z 0`.
- Context panel: `Selected route point context, P70`, with Segment 69 (P69 to P70) length `2.23606797749979 m`.

No geometry was applied or saved during this check.

## Restoration

The app now shows the saved `Route UX review` project with `electrocad.json`, Battery selected, no open dialog, and blank simulation results at 1000×700. The AT-SPI `IsEnabled` property was read back as `false` after the monitor exited. No project save was performed.

## Evidence

- [1000×700 short missing path](ellipsis-1000x700-short-error.png)
- [1000×700 long missing path](ellipsis-1000x700-long-error.png)
- [1256×756 short missing path](ellipsis-1256x756-short-error.png)
- [1256×756 long missing path](ellipsis-1256x756-long-error.png)
- [1256×756 saved P70 context](ellipsis-1256x756-p70.png)
- [Restored 1000×700 state](ellipsis-restored-1000x700.png)
