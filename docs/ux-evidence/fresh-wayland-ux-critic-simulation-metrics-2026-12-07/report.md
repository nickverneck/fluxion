# Fresh native Wayland Workbench UX critic

**Date:** 2026-12-07 (America/New_York)
**Revision:** `40b94c6abe541b789b74431060f9b83e0ab2d249`
**Source:** `prototypes/workbench-ui/src/main.rs` SHA-256 `005997a41c085e4ed261a6c787333a8b39fcd2d280942231db094ff5273462f`
**Workbench binary:** `prototypes/workbench-ui/target/debug/electrocad-workbench-prototype` SHA-256 `cbeecf4568e96ece16d7ac34379cadbb3e6b51457bbf437c06f83acba0d2acfd`

## Scope and setup

The current-head Workbench was inspected on Hyprland 0.57.2 over native Wayland (`xwayland=false`) at 1000×700 and 1256×756. AT-SPI was enabled only for this session. Orca was not installed; the GNOME screen-reader preference stayed false. Input used AT-SPI `Action.Click`, Hyprland-injected Tab, and AT-SPI `Component.grab_focus`; no physical mouse or keyboard input was tested.

The review began from the default “48 V discharge bench.” It selected Battery, Outbound, Return, and Load and checked that the selected hierarchy TreeItem and inspector agreed. It switched Design/Library, traversed the Library cards and both material reference actions with Tab, scrolled the Properties panel, resized while a lower property entry held focus, and opened the viewport camera controls. No project field was edited, no save/open operation was invoked, and no simulation was started.

## Results

No new confirmed product UX defect was reproduced. Hierarchy selection and the matching inspector worked for all four roles. The Return selection was confirmed at both sizes by a selected and focused `Return wire: Cu · AWG 12 · 2.00 m` TreeItem and the `Properties for Return wire` panel. Design and Library tabs exposed selected state and focus. The visible “More Library content below; scroll or press Tab to browse the cards” cue matched the observed flow: Tab revealed Battery, Outbound, Return, Load, and then Copper and Aluminum details/reference actions. Keyboard focus remained visible on the lower Aluminum “Copy refs” action.

The camera controls opened over the viewport without covering Fit scene or Reset view. At 1256×756, the six snap actions remained visible inside the overlay. The viewport retained the explicit “NOT TO SCALE · NO FIELD DATA” label.

### Candidate accessibility follow-up

After moving Properties to its lower end with the panel’s Down action, I called AT-SPI `Component.grab_focus` on `Return wire initial temperature in °C`. AT-SPI then reported the entry focused, but its surface-relative Y bound was −176 px at 1000×700. After resizing to 1256×756, focus remained on the same entry and its Y bound was −233 px. The screenshot showed the inspector still at the lower route-association content, so the focused temperature field was outside the visible panel.

This direct AT-SPI focus request bypasses normal sequential Tab navigation and its per-control reveal behavior. I therefore do **not** count it as a reproduced user-facing defect or add a duplicate backlog item. A useful targeted follow-up under the existing P1 #11 accessibility work is to verify that an AT-SPI Focus request to an offscreen wire property reveals the field at both sizes; if that is an intended supported path, acceptance should require a visible focus ring and an in-panel accessible bound after the request and after resize. Existing Tab-traversal evidence should remain distinguished from this direct-focus path.

### Capture-method finding

The paired 1256×756 pointer captures in the metrics evidence directory were labeled as Return selection, but both `native-vec/1256x756-return-wire.png` and `native-array/1256x756-return-wire.png` visibly show Outbound selected and the Outbound inspector. The metadata recorded the intended role rather than checking the resulting selection. This is a **capture-target calibration/evidence-label mismatch**, not a product UX defect: the screenshot and UI state agree on Outbound. The fresh verified Vec/array captures under [`verified-variant-return/`](verified-variant-return/) use AT-SPI selection assertions before labeling, confirm Return in both the hierarchy and inspector, and are pixel-identical.

Recommended evidence-tooling task: before saving a role-labeled screenshot, assert the selected AT-SPI TreeItem and corresponding `Properties for …` inspector match the intended role; fail the capture on mismatch. This would have rejected the old 1256×756 “Return” captures instead of publishing the intended target as observed state.

## Existing work that remains open

This pass does not close P1 #11’s broader physical-keyboard, screen-reader speech, X11/Wayland, display-scale, and task-based workflow validation. It also does not close P2 #8’s real wheel/trackpad delivery check or P1 #4’s remaining renderer/input/release checks. The recent round-52 task review covered Results and the magnetic probe; this pass focused on hierarchy, Design/Library, Properties, and viewport controls. No duplicate backlog item is proposed for already-tracked physical input or spoken-output gaps.

## Evidence

- [Initial 1000×700 view](walkthrough-initial-1000x700.png), [compact Return selection](selected-return-wire-1000x700.png), and [compact Library with lower Aluminum reference action focused](library-lower-focus-1000x700.png).
- [Wide verified Return selection, array](verified-variant-return/array-1256x756-return.png) and [wide verified Return selection, Vec](verified-variant-return/vec-1256x756-return.png). Both AT-SPI trees report Return selected/focused and `Properties for Return wire`; screenshot SHA-256 is identical: `3b0f733d998b43009d9cfa8977b3c9928bd0db856693f1a3e62b5a21b6f77f07`.
- [Wide Library lower Aluminum reference action focused](library-lower-focus-1256x756.png), [wide camera-controls overlay](viewport-controls-1256x756.png), [compact offscreen focused-property capture](properties-temperature-focused-1000x700.png), and [post-resize state](properties-after-resize-1256x756.png).
- [AT-SPI input log](input-log.jsonl), [walkthrough driver](critic_driver.py), [replay script](run_walkthrough.py), and [desktop before/after snapshots](workspace-before.json), [workspace-after.json](workspace-after.json), [cursor](cursor-before.json), [cursor restored](cursor-after.json), and [clients after](clients-after.json).

## Restoration and limitations

After the review, workspace 1, cursor `(364,146)`, the original Ghostty client, monitor layout, AT-SPI disabled state, toolkit-accessibility setting, and screen-reader preference matched the initial snapshot. The temporary Workbench process and window rule were removed. The selected UI state and scrolling existed only in the temporary Workbench process and did not alter the project file.

AT-SPI emitted adapter warnings about unknown signatures during tree updates, but names, roles, selected/focused states, and actions used for this review were returned. This report makes no claim about audible screen-reader output, physical input, display scale above 1×, or behavior beyond the tested sizes.
