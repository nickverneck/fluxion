# Workbench UX review: round 12

## Scope and setup

Built the current prototype with Rust 1.97.1 and ran it under managed i3 on Xvfb `:104` (1600×1000×24). This was an X11 virtual display with software rendering, not a native Wayland or high-DPI test. i3 tree geometry confirmed client sizes of **1000×700** (outer 1004×720) and **1256×756** (outer 1260×776). The GPUI/wgpu startup logged that DRI3 acceleration was unavailable on Xvfb; this review assessed layout and interaction, not rendering performance.

## Results

**Pass: single value presentation.** The Battery summary retains open-circuit voltage, voltage cutoff, and SOC cutoff. Capacity and internal resistance appear as their editable controls only; there are no separate static rows repeating those values. At both tested sizes, each editor has a clear label, SI unit (`Ah` or `Ω`), and Apply button. The inspector continues to state that capacity/internal resistance are editable and other battery properties are read-only.

**Pass: discoverability and fit.** At 1000×700, the Capacity editor begins at the bottom edge of the initial inspector view, so a short scroll is needed to reach both fields. After scrolling, both editors, units, Apply buttons, and flat-OCV model assumptions are visible together. At 1256×756, the Capacity editor is fully visible near the top; a small scroll brings the complete Internal resistance editor into view. Removing the duplicate summary rows makes the edit section easier to find, although the narrow inspector still requires a short scroll.

**Pass: model-limit copy.** The visible assumptions identify a flat-OCV battery equivalent circuit and explicitly state that electrochemical and battery thermal states are not modeled.

**Pass: keyboard Apply and model reflection.** At 1256×756, changed Capacity from 30 Ah to 36 Ah using the input, Tab, and Enter. The Apply action updated the hierarchy subtitle to `48 V · 36 Ah`, the input retained `36`, and the run state showed the design had been updated. This verified that the displayed summary follows the same model as the editor.

No new blocker was found. The short scroll at 1000×700 is a remaining usability detail, but it does not pass duplicate values before reaching the editors and does not prevent the fields from being found.

## Screenshots

Disposable local screenshots under `/tmp`:

- Fresh Battery inspector, 1000×700: `/tmp/electrocad-ux12-initial-1000x700.png`
- Both battery editors visible after inspector scroll, 1000×700: `/tmp/electrocad-ux12-editor-1000x700.png`
- Keyboard Apply reflected in Battery hierarchy and editor, 1000×700: `/tmp/electrocad-ux12-keyboard-apply-result-1000x700.png`
- Battery inspector at the top, 1256×756: `/tmp/electrocad-ux12-battery-1256x756-top.png`
- Both editors visible, 1256×756: `/tmp/electrocad-ux12-battery-1256x756.png`
- Tab/Enter Apply reflected in Battery hierarchy and editor, 1256×756: `/tmp/electrocad-ux12-keyboard-apply-confirmed-wide.png`

## Limits

The native X server remains unavailable from this TTY because `Xorg.wrap` only permits console users; no Wayland compositor was installed. This pass did not exercise a screen reader, high-DPI scaling, or native GPU rendering.
