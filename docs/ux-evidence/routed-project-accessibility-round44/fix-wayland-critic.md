# Routed project accessibility fixes — native Wayland and AT-SPI review

## Environment and activation

- Hyprland 0.57.2, native Wayland (`xwayland=false`), NVIDIA GeForce RTX 3080, HDMI-A-1 at 3840×2160, compositor scale 1.
- Fresh updated workbench process 373432, workspace 4. The saved V2 `Route UX review` project was opened from `/tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json`.
- `at-spi-dbus-bus.service` was initially running but its socket refused connections. Restarting that user service made the socket usable. The session-bus property `org.a11y.Status.IsEnabled` initially read `false`; it was temporarily set to `true` to activate AccessKit because no Orca/Accerciser reader was installed. System Python GI Atspi 2.62.2 then initialized successfully and the desktop tree included `electrocad-workbench-prototype`.
- This temporary activation validates the exported AT-SPI tree and announcement events. It does not establish spoken output from Orca or another screen reader.

## Routed inspector and saved state

At 1256×756, the saved Outbound P70 summary displayed `Saved · Outbound · P70/70` and `x 69 m · y 0 m · z 0 m`. The Geometry section showed Point 70 of 70, route total ≈116.483 m, and incoming Segment 69 (P69 → P70) ≈2.23607 m. The route point was selected by entering 70 in the Point number field and activating Go. The project remained saved.

The actual AT-SPI tree exposed:

- A `status bar` named `Saved · Outbound · P70/70`, with a description identifying saved geometry and exact SI coordinates `(69, 0, 0)` and distinguishing a separate unapplied draft.
- A `panel` named `Selected route point context, P70`, with a description containing the exact coordinates and full-precision Segment 69 length `2.23606797749979 m`.
- A `status bar` for project feedback, named with the full underlying path/error rather than the shortened visible copy.

## Live status announcements

A D-Bus monitor subscribed to `org.a11y.atspi.Event.Object` / `Announcement` on the accessibility bus.

- Opening a missing path emitted `Could not read /tmp/no-such-electrocad-round44-project-with-a-long-name.json: No such file or directory (os error 2)` with `detail1=1` (polite).
- Reopening the saved fixture emitted `Opened /tmp/electrocad-route-point-jump-root-3na9gian/electrocad.json`, also with `detail1=1`.
- The missing-file event's status node had the `status bar` role and its Accessible name contained the complete error string.

This confirms the live status property reaches the AT-SPI adapter and produces announcement events. No speech engine was present to verify pronunciation or spoken timing.

## Disabled state during a run

To keep a run active long enough to inspect, the unsaved Battery capacity was temporarily changed from 20 Ah to 1,000,000 Ah. Run Until was started toward 1,000,000,000,000 s and canceled at 486,848 simulated seconds (486,848 reports). While it was active, the UI visibly muted the project controls and the AT-SPI tree reported:

- `Project name` and `ElectroCAD project file path`: `ENABLED=false`, `SENSITIVE=false`.
- `Save project` and `Open project`: `ENABLED=false`, `SENSITIVE=false`.

The explicit Open replacement prompt was used to reopen the saved fixture. Capacity returned to 20 Ah, the project status returned to SAVED, and result metrics cleared. The project was not saved during this test.

## Remaining UI issue: compact error truncation at 1000×700

At 1256×756, the updated long missing-file feedback showed a visible ellipsis: `Open failed · no-such-electrocad-…`.

At 1000×700, the same 33-character compact text is still clipped by the narrower project panel before its explicit ellipsis; the visible line ends at approximately `Open failed · no-such-ele`. The complete error remains available in the AT-SPI status name and announcement. The truncation bound should be sized for the compact 1000×700 layout, or the UI should use a true width-aware ellipsis/wrapping treatment.

Evidence: [1000×700 long error](fix-1000x700-long-error.png), [1256×756 long error](fix-1256x756-long-error.png), [successful Open](fix-1256x756-open-success.png), [active-run disabled state](fix-1256x756-active-disabled.png), and [P70 accessible context](fix-1256x756-p70-accessible-context.png).

## Restoration and scope

The app was restored to workspace 4, 1000×700, saved `electrocad.json`, Battery selected, default camera, Properties at the top, and blank results. Finally `org.a11y.Status.IsEnabled` was set back to `false` and read back as `false`. No design edits were saved.

P2 #4 is not fully complete: 1000×700 still needs a visible error ellipsis, and spoken screen-reader output remains unverified because Orca is not installed. The source-level live status, AT-SPI announcement event, full accessible error name, P70 context, and disabled state were verified.
