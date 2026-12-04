# Bare-conductor diameter inspector: native Wayland review

## Result

The read-only diameter readout worked on the copied, routed V2 project at both **1256×756** and **1000×700**. It displays a nominal bare-conductor value derived from the selected AWG and identifies the AWG basis and the fact that insulation is excluded. The compact layout wraps the value and note onto additional lines, but the complete group fits inside Properties after scrolling to it.

The field updates after applying an AWG change. The summary is not keyboard focusable and does not add a Tab stop: from **Apply Outbound wire conductor size**, Tab moved directly to **Outbound wire initial temperature** at 1000×700. The same transition was also observed at both sizes on the same build during the preliminary pass.

## Method

I launched a fresh Workbench process (**PID 21497**) on workspace 4 under Hyprland 0.57.2 on native Wayland (`xwayland=false`), HDMI-A-1 at scale 1. The client was resized to 1256×756 and 1000×700. The original workspace 2 was empty, and the only pre-existing client was Ghostty on workspace 1.

The tracked 70-point route example had `schema_version: 3`, despite earlier UX-review notes describing it as V2. For the acceptance check I made a disposable V2 conversion using the documented project format: preserved the named roles and SI route points, removed V3 `instance_id` fields, changed the load object back to V2 `load_resistance_ohm`, and set `schema_version` to 2. The app opened that V2 copy successfully and selected Outbound. The conversion file's SHA-256 was recorded in [the fixture hash record](live-wayland-2026-12-04-a/fixture-v2-sha256-before.txt); the temporary fixture and relative-path symlinks were removed after review.

AT-SPI was enabled temporarily to inspect names, descriptions, focusability, and bounds. Buttons and keys were activated using Hyprland synthetic pointer and keyboard events; AT-SPI supplied the focus and tree observations. No physical mouse or keyboard and no spoken screen reader were used. The project became unsaved after the AWG edits, was never saved, and the disposable Workbench was closed.

## Results

At 1256×756 with the V2 fixture's default AWG 12, the visible label was **Bare conductor diameter: ≈2.05253 mm** and the note read **Nominal AWG 12; insulation excluded.** The bounds and full accessibility strings are in [the AWG 12 tree](live-wayland-2026-12-04-a/v2-awg12-wide-initial-view.json), with the [native capture](live-wayland-2026-12-04-a/v2-awg12-wide-initial-view.png).

AT-SPI exposed the summary as a non-focusable panel:

- Name: `Outbound wire bare conductor diameter: 2.0525253884939479e-3 m`
- Description: `Nominal bare-conductor diameter calculated from the AWG diameter equation for AWG 12. The exact round-trip SI value is 2.0525253884939479e-3 m. Insulation is excluded.`
- Focusable: `false`

Applying **AWG 0** on the wide layout changed the visible and accessible value to **≈8.25146 mm** and `8.2514628021714640e-3 m`; see [the capture](live-wayland-2026-12-04-a/v2-awg0-wide.png) and [bounds/accessibility JSON](live-wayland-2026-12-04-a/v2-awg0-wide.json).

At 1000×700, one Properties-down action after resizing brought the readout fully into view. Applying **AWG 40** updated it to **≈79.8711 µm** and `7.9871085132345097e-5 m`. The summary occupied `[797, 376, 184, 80]`, inside the Properties viewport ending near y=480. Its metric value wraps to a second line, and the insulation note wraps to two lines; all text remained visible. See [the compact capture](live-wayland-2026-12-04-a/v2-awg40-compact.png) and [bounds/accessibility JSON](live-wayland-2026-12-04-a/v2-awg40-compact.json).

At the compact size, Tab from Apply moved to **Outbound wire initial temperature**. The diameter group remained `focusable=false` and never received focus. The focused temperature entry and the full diameter accessible string are recorded in [the post-Tab tree](live-wayland-2026-12-04-a/v2-awg40-compact-after-tab.json) and [capture](live-wayland-2026-12-04-a/v2-awg40-compact-after-tab.png). This confirms the summary adds no sequential Tab stop.

## Findings and limits

The native screen still contains wording that conflicts with the new property. The viewport overlay says **NO COMPONENT POSES, TERMINAL LOCATIONS, OR DIAMETER**, while Properties gives a derived nominal bare-conductor diameter. The [wide V2 capture](live-wayland-2026-12-04-a/v2-awg12-wide-initial-view.png) shows those statements at the same time. The route-length description also says **conductor diameter are not modeled**; this full wording is visible in the [wide preliminary capture](live-wayland-2026-12-04-a/wide-after-two-more-up.png). The intended meaning is that the application does not render a diameter-scaled conductor solid; the current wording can read as though the diameter itself is unknown. Narrowing both statements to clarify that conductor solids/diameter-scaled geometry are absent will remove the conflict. This is a wording issue, not a problem with the derived value calculation.

Resizing preserves the Properties scroll position, so the first frame after switching sizes may leave the row partly outside the viewport. At 1000×700 the initial post-resize group bounds were `[797, 440, 184, 80]`, past the viewport edge; one scroll action moved it to `[797, 376, 184, 80]` and the screenshot confirmed the complete text. Returning to 1256×756 after compact Tab focus also required scrolling to bring the readout back into view. During that return, AT-SPI bounds for some scrolled controls did not always match the pixels until the inspector was scrolled again. This is resize/inspector context covered by the broader [P1 #11 accessibility review](../../backlog.md) and [P1 #35 resize focus-reveal work](../../backlog.md), rather than a diameter-specific task.

The first captures used a V3 copy before the schema mismatch was noticed. They remain in the unique evidence folder as preliminary observations; the V2 captures linked above are the acceptance evidence. No simulation was run, and the test does not validate a conductor solid, insulation thickness, or any electromagnetic result.

## Cleanup

Only PID 21497 was terminated. Workspace 2 is active again, cursor position is `(1920, 1080)`, the only remaining client is the original Ghostty on workspace 1, toolkit accessibility is `true`, screen-reader preference is `false`, and AT-SPI is `false`. The before/after desktop snapshots are in [environment-before.json](live-wayland-2026-12-04-a/environment-before.json) and [environment-after.json](live-wayland-2026-12-04-a/environment-after.json). The V2 fixture hash before removal is retained in [fixture-v2-sha256-before.txt](live-wayland-2026-12-04-a/fixture-v2-sha256-before.txt) and [fixture-sha256-after.txt](live-wayland-2026-12-04-a/fixture-sha256-after.txt).

## Follow-up resolution

The conflict recorded in “Findings and limits” was present in this historical capture. The current source now says that conductor solids are not rendered, while the inspector separately reports nominal AWG-derived bare-conductor diameter. A fresh rebuilt-app check is recorded in the [copy-correction Wayland retest](copy-correction-wayland.md); this historical capture remains unchanged.
