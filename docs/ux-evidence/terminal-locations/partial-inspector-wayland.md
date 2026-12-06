# P2 #39 native Wayland review: partial terminal locations

**Date:** 2026-12-06
**Reviewer:** Fresh native Wayland UX/accessibility retest
**Result:** Pass. Saved and absent terminal states remain legible and individually named at both target window sizes.

## Environment and cleanup

The current Workbench prototype was run as a native Wayland client (`xwayland=false`) under Hyprland 0.57.2 on `wayland-1`. The focused HDMI-A-1 output was 3840×2160 at scale 1 and 30 Hz. The Workbench used GPUI and its direct-wgpu viewport. Exact client sizes were 1000×700 and 1256×756, positioned at (100,100); compositor-reported geometry and client metadata are in [`input-log.jsonl`](partial-inspector/input-log.jsonl) and the snapshots.

Only workspace 1 existed, so the temporary Workbench was floated over that workspace. The pre-test Ghostty client was at (22,22), size 3796×2116, on workspace 1. After closing only the Workbench, Hyprland reported Ghostty at the same position, size, and workspace, with no portal dialog remaining. Accessibility was temporarily enabled for AT-SPI inspection and restored to `AT-SPI=false`, `toolkit-accessibility=false`, `screen-reader=false`; before/during/after state is preserved in [`accessibility-before.json`](partial-inspector/accessibility-before.json), [`accessibility-enabled.json`](partial-inspector/accessibility-enabled.json), and [`accessibility-restored.json`](partial-inspector/accessibility-restored.json).

The two disposable V5 fixtures were written under `/tmp/electrocad-p39-ux-20261206/` and removed after inspection. Their SHA-256 values were:

- Partial: `72add1d325e57795d49c6abc2604d02939f08e34ee7c8589db9f797ccdb5eb13` — Load A at `(1.4, 0, 0.35) m`, Load B absent, Battery has no terminal locations.
- Empty: `2fd90a4bce4b1bed610df0e1a4d9bd2354478aefba7b12b2e427fb246940eb45` — no terminal locations for any component.

## Results

| Case | 1000×700 | 1256×756 |
|---|---|---|
| Partial Load | After one Properties Down action, both rows were fully inside the panel: A with exact `x = 1.4 m; y = 0 m; z = 0.35 m`, B with “No location saved.” The scroll control retained a visible focus outline. [Screenshot](partial-inspector/partial-load-scrolled-1000.png) · [AT-SPI tree](partial-inspector/partial-load-scrolled-1000.json) | Both rows were visible without scrolling; A coordinates and B’s “No location saved” were legible and did not overlap other controls. [Screenshot](partial-inspector/partial-load-1256.png) · [AT-SPI tree](partial-inspector/partial-load-1256.json) |
| Partial Battery | Both positive and negative rows said “No location saved.” The canvas marker list still had only the saved Load A item. [Screenshot](partial-inspector/partial-battery-1000.png) · [AT-SPI tree](partial-inspector/partial-battery-1000.json) | Both Battery rows were visible; the marker list still contained only Load A. [Screenshot](partial-inspector/partial-battery-1256.png) · [AT-SPI tree](partial-inspector/partial-battery-1256.json) |
| V5 with no terminal locations | Battery positive/negative absent rows were visible; the project had no terminal-symbol list. The V1 illustrative scene appeared under its existing not-to-scale/no-field-data label. [Screenshot](partial-inspector/empty-project-1000.png) · [AT-SPI tree](partial-inspector/empty-project-1000.json) | Same absence rows and no marker list; the illustrative fallback remained labeled. [Screenshot](partial-inspector/empty-project-1256.png) · [AT-SPI tree](partial-inspector/empty-project-1256.json) |

AT-SPI exposed the saved Load A inspector row with its exact SI coordinates. The absent Load B and both absent Battery terminals each exposed the component/terminal name and the description “No project-space terminal location is saved for this terminal; no position or pose is inferred.” The saved marker list contained exactly one child for Load A; in the wholly empty fixture, no marker list was mounted. Representative full accessible names, descriptions, extents, selected hierarchy rows, and native-client flags are in the linked snapshots.

No overlap or focus loss was observed in the inspected Properties rows. At 1000×700, scrolling the Load Properties panel once was necessary to bring the second row fully inside its viewport; after scrolling, both names and values were visible, with a focus outline on the scroll control. At 1256×756, both Load rows fit without scrolling.

## Limits

This was a visual and AT-SPI review on one Hyprland session, one 4K scale-1 output, and a native Wayland client. It did not use Orca speech, physical mouse/trackpad input, another compositor/display scale, or exhaustive canvas hit testing. No automated tests were run during this UX review.
