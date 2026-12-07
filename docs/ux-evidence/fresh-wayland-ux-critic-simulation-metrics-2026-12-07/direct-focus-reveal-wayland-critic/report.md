# Fresh native Wayland direct-focus reveal check

**Date:** 2026-12-07 (America/New_York)
**Revision:** `40b94c6abe541b789b74431060f9b83e0ab2d249`
**Source SHA-256:** `f4f35afc4569613a1f3725a46e5f64ea74f1cdc0b2f714acb215ce3c7904e517`
**Workbench binary SHA-256:** `40f4e9db4488202029317112bfb065a5ece526aad39471dc040160b6bc160f7f`

## Result

The direct AT-SPI focus request did **not** reveal the Return wire initial-temperature entry at either tested size. `Component.grab_focus` returned true and AT-SPI marked the entry focused, but its bounds did not move and the screenshots showed no visible focus ring.

- At **1000×700**, the entry remained at `[797, -432, 100, 37]` before and after focus. The screenshot stayed on the lower route-association and model-assumptions content; the target was outside the visible Properties column. See [compact before](compact-properties-bottom-1000x700.png), [compact after](direct-focus-revealed-1000x700.png), and the [AT-SPI focus check](direct-focus-revealed-1000x700-check.json).
- I resized with focus held. At **1256×756**, the entry remained focused and appeared at `[977, 132, 172, 37]` inside the visible Properties column. The [resize capture](resize-held-focus-1256x756.png) shows the entry, but its border has no accent focus ring. A pixel check found zero pixels matching or within 8 RGB values of the configured accent color in the entry bounds.
- I moved focus to the already-selected Copper radio without activating an edit, scrolled Properties down again, then directly focused the temperature entry at wide size. Its bounds stayed at `[977, -275, 172, 37]`; the wide after screenshot again shows only lower Properties content and no target or ring. See [wide before](wide-properties-bottom-1256x756.png), [wide after](direct-focus-revealed-1256x756.png), and the [wide AT-SPI focus check](direct-focus-revealed-1256x756-check.json).

The AT-SPI `SHOWING` state was true even when the entry bounds placed it above the visible Properties content, so that state alone was not treated as proof of visibility. The adapter exposed no usable scroll-pane or Properties viewport ancestor for the entry. `Properties for Return wire` is a heading with small extents; I used the screenshots and the entry's own extents for the visibility judgment. Those extents are app-local in this adapter.

## State and restoration

No project field was edited, no project save/open action was used, and no simulation was started. The same selected tree item, `Return wire: Cu · AWG 12 · 2.00 m`, and `Properties for Return wire` heading are present in all five captured trees. Their normalized selection fingerprint is `55f1705cdc2706c5ff60fea115f26f13097ba3b73dfa50271c50a7130d115d2b`. The normalized UI-visible design/run-label fingerprint is identical across the captures: `8ad49113ef73bc54c2a9e19e809d644fefc29623ca7497ad2be0bdbb691abea3`. These are accessibility-tree fingerprints, not hashes of the prototype's private in-memory project model.

The temporary Workbench was closed. Workspace 1, the original focused Chrome window, cursor `(364,146)`, client set, and monitor geometry/layout matched the initial snapshot. After the driver process exited, AT-SPI was disabled again; `toolkit-accessibility=false` and `screen-reader-enabled=false` also matched their initial values. See [restoration check](restoration-check.json), [before snapshot](desktop-before.json), [after snapshot](desktop-after.json), and [external post-exit accessibility state](external-accessibility-after.json).

AT-SPI emitted adapter warnings about unknown signatures. Orca was not available; no speech or screen-reader output was tested. The driver captured all five UI states before its final comparison exited with an error: that comparison included bounds, which naturally change on resize. The normalized tree comparison above excludes bounds and confirms that selection and UI-visible design/run labels stayed stable. The error and adapter warnings are retained in [driver.stderr.log](driver.stderr.log); [workbench.log](workbench.log) is empty.

## Evidence files

- Compact pre-focus and post-focus screenshot/tree pairs: `compact-properties-bottom-1000x700.*`, `direct-focus-revealed-1000x700.*`
- Resize-held-focus screenshot/tree: `resize-held-focus-1256x756.*`
- Wide pre-focus and post-focus screenshot/tree pairs: `wide-properties-bottom-1256x756.*`, `direct-focus-revealed-1256x756.*`
- [Interaction summary](interaction-summary.json), [state fingerprints](state-fingerprints.json), [driver](critic.py), [Hyprland version](hyprland-version.txt), and desktop/accessibility snapshots
- [SHA256SUMS](SHA256SUMS) covers every evidence file in this directory except itself
