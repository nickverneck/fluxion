# Fresh native Wayland retest — magnetic probe provenance layout

**Date:** 2026-12-07 (America/New_York)

**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at scale 1, RTX 3080.

**Result:** P2 backlog item #50 is resolved in the tested paths. Compact provenance and all four route-direction controls stayed within their groups at 1000×700 and 1256×756. A separate keyboard-focus loss after reset was reproduced at both sizes and recorded as P2 item #51.

## Build and setup

The current Workbench was built with [the recorded command and hashes](build-inputs.txt). The test ran in a temporary floating native Wayland client on workspace 3. Before the review, the compositor had one Ghostty client on workspace 1. AT-SPI and toolkit accessibility were enabled only for this review; the screen-reader preference remained off.

The complete and incomplete V5 projects in this directory are disposable copies. The complete fixture declares Outbound Start → Battery positive, Outbound End → Load A, Return Start → Battery negative, and Return End → Load B. The incomplete fixture omits the Return End attachment. I opened both through the Workbench, ran each to 5 s, and did not save either project. The probe used `(0.5, 0.025, 1.0) m` for finite off-route samples.

## P2 #50 layout result

At 1000×700 with inferred directions, the visible tags read `Inferred`; the Outbound and Return groups occupied `[185,318,288,52]` and `[481,318,288,52]`. Their options occupied `[185,341,52,29]`, `[241,341,61,29]`, `[481,341,52,29]`, and `[537,341,61,29]`. The Results column is x=176…778. Both complete groups and all options remained inside that column. The screenshot shows the field result, full probe card, readable tags, and non-overlapping controls in [the compact inferred view](complete-inferred-visible-1000.png); matching accessible names and extents are in [its AT-SPI snapshot](complete-inferred-visible-1000.json).

At 1256×756, the groups occupied `[253,270,343,52]` and `[604,270,343,52]`. Their options occupied `[253,293,52,29]`, `[309,293,61,29]`, `[604,293,52,29]`, and `[660,293,61,29]`. The Results column is x=244…956. The complete inferred view and its field sample are visible in [the wide screenshot](inferred-wide-after-resize-1256.png), with [AT-SPI bounds](inferred-wide-after-resize-1256.json).

With manual overrides, both sizes showed the short `Manual` tag, separated radio options, and a visible `Use inferred directions` action. Its bounds were `[185,330,584,31]` at 1000×700 and `[253,332,694,29]` at 1256×756. The compact manual/reset row appears in [this screenshot](manual-reset-visible-1000.png); the wide equivalent is [here](manual-reset-visible-1256.png). The button’s accessible name and description are present in each snapshot.

On the incomplete project at 1256×756, both unselected groups identified `unavailable; choose manually`, the explanatory message appeared, and the reset action was absent. After selecting Outbound Along and Return Against, both tags changed to `Manual`, field sampling worked, and the controls stayed inside their rows. See the [incomplete fallback](incomplete-project-open-1256.png), [unselected AT-SPI state](incomplete-run-complete-1256.json), and [manual state](incomplete-manual-1256.png). The compact incomplete-project manual state is also captured in [this screenshot](incomplete-manual-1000.png).

These measurements resolve the previously observed provenance/control overlap and right-edge clipping at both supported sizes. The visible tags are concise while the accessible group labels/descriptions retain the full provenance.

## Reset focus finding — P2 #51

At 1000×700, Tab from the Return option focused `Use directions inferred from declared terminal attachments` at `[185,330,584,31]`, recorded in [the focused snapshot](reset-key-focused-1000.json). Pressing Space cleared both manual overrides and restored selected Outbound Along and Return Against radios. The reset button then disappeared and AT-SPI focus fell back to the Workbench frame; the after-state is in [this snapshot](inferred-after-space-1000.json).

The same behavior reproduced at 1256×756. Before activation the reset action was focused at `[253,332,694,29]` in [the focused snapshot](reset-key-focused-1256.json). Space restored the inferred radio selections but left the frame focused in [the after snapshot](inferred-after-space-1256.json). AT-SPI Click also restored the inferred selections and left the frame focused; see [its after snapshot](inferred-after-atspi-reset-1256.json). This is tracked separately in [P2 backlog item #51](../../../backlog.md).

## Cleanup and limits

The Workbench and temporary portal process were closed. Hyprland returned to the original Ghostty client; workspace, monitor, cursor, accessibility settings, session variables, Hyprland version, and Hyprland configuration hash all compare exactly with the baseline in [cleanup validation](cleanup-validation.txt). Hyprland’s Lua `closewindow` function was unavailable, so cleanup used the isolated Workbench PID’s SIGTERM fallback. No other client was signaled.

The run used compositor-generated keyboard events and AT-SPI actions. Physical keyboard/mouse, audible screen-reader speech, high-DPI scaling, and other window sizes were not tested. The displayed fields are application output; this review validates layout and interaction only, not magnetic-field physics.

Scripts, input events, and raw state are in this directory. [SHA256SUMS.txt](SHA256SUMS.txt) covers the evidence files other than itself.
