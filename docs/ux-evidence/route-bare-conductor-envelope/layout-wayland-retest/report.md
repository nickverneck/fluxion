# Route envelope layout retest on native Wayland

## Result

The 420 px route badge fix passes the requested two-size layout retest. The complete badge text remains visible, the Fit scene control has positive visual and AT-SPI clearance at both tested sizes, and the other visible camera and metrics overlays are separate from the badge. Fit scene and route selection both worked. No project edits were saved and no simulation was run.

## Test setup

- Date: 2026-12-06 (local time, America/New_York).
- Display: Hyprland 0.57.2, Wayland `wayland-1`, 3840×2160 monitor at scale 1.
- App: `prototypes/workbench-ui/target/debug/electrocad-workbench-prototype`, SHA-256 `6dffbdc6b05110e1a5c3699db4968aa3f93368adf6887406e3f7285d666553f5` (103,141,192 bytes; built 2026-12-06 00:12:51 -0500). The parent confirmed the current source had passed `cargo build`; this retest launched that binary directly.
- Native Wayland: compositor reported `xwayland=false` for the app at both sizes.
- Fixture: copied V3 routed conductor fixture, SHA-256 `883b028e019f33f79d5512c0c291c5f9b7c4949d8a82b3b31183b683c7f58f7c`.
- App window: floating at screen position (100,100); tested at exactly 1000×700 and 1256×756. AT-SPI extents below are client-local coordinates from the GPUI/AccessKit bridge.

## Layout findings

The accessible badge name contained the complete visible copy:

> BARE-METAL ENVELOPES · TRUE SCALE  
> CENTERLINES ARE VIEW GUIDES · NO INSULATION/TERMINALS/POSES

Its complete accessible description was also present: “Wire surface meshes use the AWG-derived nominal bare diameter at the SI route scale. The f32 viewport may not resolve thin radii and does not exaggerate them. The always-visible centerlines are view guides for measurement and selection; they are not conductor surfaces. Insulation, terminal attachments, and component poses are not rendered.”

| Window | Badge bounds | Fit scene bounds | Horizontal gap | Other visible controls and overlays |
|---|---:|---:|---:|---|
| 1000×700 | `[189,111,378,67]` | `[607,111,70,29]` | 40 px | Reset camera `[685,111,80,29]`; reference scale `[193,401,229,63]`; camera view controls `[653,438,112,30]`; simulation result metrics `[12,623,976,57]` |
| 1256×756, Outbound selected | `[257,111,420,67]` | `[693,111,70,29]` | 16 px | Reset camera `[771,111,80,29]`; focus selected route point `[859,111,84,29]`; reference scale `[261,453,229,63]`; camera view controls `[831,490,112,30]`; simulation result metrics `[12,675,1232,57]` |

The badge has no AT-SPI bounding intersection with Fit scene, Reset camera, or the selected-route focus control at wide size. The visible camera controls, reference-scale panel, and result metrics occupy separate bounds from the badge at both sizes. This fixture exposes no probe overlay, so there was no active probe overlay to measure. The compact and wide screenshots show the entire badge wording, including the final `POSES` text, without clipping.

## Interaction findings

- AT-SPI activated **Fit scene to viewport** at 1256×756; the action returned success and the control received focus.
- AT-SPI selected **Return wire** in the hierarchy. A native Wayland pointer click on the visible outbound route then selected **Outbound wire**; the post-click accessibility tree marked Outbound selected and Return unselected.
- These actions only changed view/selection state. No Save action or simulation command was issued.

## Evidence files

- `fixture-1000.png` / `fixture-1000.json`: 1000×700 visual and AT-SPI state.
- `outbound-1256.png` / `outbound-1256.json`: 1256×756 with Outbound selected, including the critical Fit scene bounds.
- `fit-clicked-1256.png` / `fit-clicked-1256.json`: successful Fit scene activation.
- `return-selected-1256.json` and `route-picked-1256.png` / `route-picked-1256.json`: hierarchy and viewport route selection.
- `input-log.jsonl`: timestamped AT-SPI and compositor actions.
- `environment-before.json` and `environment-after.json`: desktop state before and after the retest.
- `binary-stat.txt`, `binary.sha256`, `repository-head.txt`, `fixture-v3.json`, and `fixture-v3.sha256`: executable and fixture identity.

## Restoration

The app was closed without saving. The original Ghostty window is the only remaining compositor client; workspace 1 is active and is the only listed workspace. Cursor position is restored to `(600,265)`. Toolkit accessibility and screen-reader settings are `false`, and AT-SPI `IsEnabled` is `false`. Monitor mode and scale remain at their original 3840×2160 and 1× settings. The before/after snapshots record these values.
