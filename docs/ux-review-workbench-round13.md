# Workbench UX review: round 13

## Scope and setup

Built the current workbench with Rust 1.97.1 and inspected the selected outbound/return wire editors under managed i3 on Xvfb with software rendering. The minimum client area was exactly **1000×700** (outer window 1004×720); the wide client area was exactly **1256×756** (outer window 1260×776). The 1000×700 interaction continued across two short Xvfb sessions after the first virtual server exited; the second session retained all wire changes through the wide resize. DRI3 acceleration was unavailable, so this was a layout/interaction check, not a GPU performance assessment. Native Xorg/Wayland was unavailable from the TTY.

## Results

**Pass: editor presentation and derived properties.** Selecting Outbound or Return updates the inspector heading and highlights the corresponding hierarchy entity. The inspector describes material, AWG, and length as editable, and derived values and thermal settings as read-only. For copper AWG 12, the visible summary showed a 0–200 °C profile range, 3.309 mm² bare area, ambient temperature, and convection. After a short inspector scroll, the controls showed Copper/Aluminum choices, a whole-number AWG field, and a length field with `m`; Apply controls were visible. The wire assumptions remain labeled as a flat-OCV circuit with lumped wire heating/cooling; the workbench separately labels the 3D scene illustrative and not to scale. No static material/AWG/length rows duplicate the editable controls.

**Pass: independent values for both conductors.** In one session, selected Return and changed its length from 2 m to 3 m with Enter. The hierarchy showed Return `Cu · AWG 12 · 3.00 m`; after switching to Outbound, its editor still showed AWG 12 and 2 m. Changing Outbound from Copper to Aluminum updated only its hierarchy subtitle and status; switching to Return still showed Copper and 3 m. On the wide layout, Tab→Space changed Return to Aluminum while retaining Return AWG 12/3 m and Outbound Aluminum AWG 12/2 m. Changing Outbound AWG from 12 to 10 with Enter updated that wire; switching back to Return showed its independent Aluminum AWG 12/3 m values. Thus edits stayed with the selected conductor across selection changes.

**Pass: layout at both dimensions.** At 1000×700 the derived rows and controls use the scrollable inspector; a short scroll exposes the editors without clipping them. At 1256×756, the material selector, AWG and length controls, model assumptions, hierarchy, viewport, and simulation controls were visible without overlap. Selected wire values remained legible in the hierarchy and inspector.

**Keyboard paths exercised.** AWG 12→10 and length 2→3 were entered and applied with Enter. For the material choice, focused Copper, pressed Tab, then Space; Aluminum became selected and the hierarchy/status updated. After focusing Copper, Right then Left left Copper selected, kept the focus outline on Copper, and did not change status. Because these custom controls expose RadioButton semantics, the missing arrow-key navigation is tracked as P2 #12. No screen reader was used.

## Not exercised

The Xvfb process exited before I could run the wire model or create a prior result snapshot. This pass did not test invalid AWG/length feedback, unchanged-edit preservation of an existing result, numerical response after a wire edit, next Run ID/t=0 in the live UI, or the active-worker disabled state. The code reviewer independently passed the 49 prototype tests covering invalid/unchanged/changed/active-run behavior and result reset, but that is not a substitute for those live interactions. No blocker was found in the paths exercised; P1 #6 has a focused visual/selection pass, while the unexercised end-to-end paths remain open for future UX validation.

## Screenshots

Disposable local screenshots under `/tmp`:

- Fresh Battery view at 1000×700: `/tmp/electrocad-wireux13-initial-1000x700.png`
- Outbound selection and derived summaries at 1000×700: `/tmp/electrocad-wireux13-outbound-selected.png`
- Outbound editors after scroll at 1000×700: `/tmp/electrocad-wireux13-outbound-editor-window-1000x700.png`
- AWG draft and Enter-applied result at 1000×700: `/tmp/electrocad-wireux13-awg-edit-draft-1000x700.png`, `/tmp/electrocad-wireux13-awg-applied-1000x700.png`
- Return selection and editors at 1000×700: `/tmp/electrocad-wireux13-return-selected-1000x700.png`, `/tmp/electrocad-wireux13-return-editor-1000x700.png`
- Return length update and Outbound isolation at 1000×700: `/tmp/electrocad-wireux13-return-length-updated-1000x700.png`, `/tmp/electrocad-wireux13-outbound-after-return-edit-1000x700.png`
- Outbound material update and Return isolation at 1000×700: `/tmp/electrocad-wireux13-outbound-aluminum-1000x700.png`, `/tmp/electrocad-wireux13-return-after-outbound-edit-1000x700.png`
- Return material keyboard activation at 1256×756: `/tmp/electrocad-wireux13-return-space-aluminum-1256x756.png`
- Outbound AWG 10 and Return AWG 12/3 m after selection at 1256×756: `/tmp/electrocad-wireux13-outbound-awg10-wide-1256x756.png`, `/tmp/electrocad-wireux13-return-after-outbound-awg10-wide-1256x756.png`
- Copper radio before and after Right/Left: `/tmp/electrocad-wireux13-radio-before-arrow.png`, `/tmp/electrocad-wireux13-radio-after-right.png`, `/tmp/electrocad-wireux13-radio-after-left.png`

## Limits

This was Xvfb/i3 software rendering; it did not validate native Wayland, high-DPI scaling, screen-reader behavior, or GPU pacing. The active simulation/result-preservation workflows listed above remain untested live.
