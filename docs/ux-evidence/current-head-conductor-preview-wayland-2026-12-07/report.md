# Current-head conductor preview keyboard and discovery review

## Environment and method

- Reviewed the Workbench at commit `c1e842c` on Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160, scale 1. The current head is `8c04eb6`; it adds only headless trajectory code and documentation, and `prototypes/workbench-ui` is unchanged between the two commits.
- Launched `./prototypes/workbench-ui/run.sh`; resized the Workbench to 1000×700 and 1256×756.
- Enabled toolkit accessibility and AT-SPI for this review. The screen-reader preference stayed false; no Orca speech was tested.
- Ran the read-only demo for one simulated hour, then inspected Results with AT-SPI and Hyprland-generated key events. No design values were edited and no project was saved.
- Closed the Workbench, restored toolkit accessibility and AT-SPI to false, kept the screen-reader preference false, returned the cursor to `(353,295)`, and verified the original Ghostty/Chrome windows and sizes remained. The original desktop was on workspace 2 with Chrome; Ghostty remained on workspace 1.

## Finding — add a keyboard-reachable destination for the local field preview

**Priority: P2.** The six local conductor metrics and their model caveat are available and correctly named for assistive technology, but they sit below plots, sample values, and magnetic-probe content in the scrollable Results view. The pinned Results header offers direct jumps to Ledger and Tolerance, but not to the local field preview.

From the Results top position, reaching all six metrics and the full caveat required six activations of **Scroll Results downward** at 1000×700 and five at 1256×756. Each activation moves up to 160 px. The step counts were confirmed from the live scroll position and AT-SPI extents. See [the compact run view](one-hour-1000x700.png), [the compact readout and caveat](conductor-preview-1000x700-caveat.png), and [the wide readout](conductor-preview-1256x756.png).

The keyboard path is longer and does not expose the metrics visually: from **Show Results view**, 26 forward Tab presses reach **Return conductor preview** at 1000×700. That reveals the preview controls, but the first metric remains below the viewport (`Jz` begins at y=613 in a 700 px window). A `PageDown` key event did not move the Results scroll position. The sequential Tab traversal did not reach the pinned **Scroll Results downward** action. The [focus capture](keyboard-26-tab-preview-focus-1000x700.png) shows the preview radio focused while its metrics are below the visible Results area.

This differs from **P2 #52**, which adds the Ledger/Tolerance destinations and verifies End-to-ledger navigation, and **P2 #53**, which fits the readout and caveat when the user reaches it. It is also separate from the earlier screen-reader checks: the metrics and units are present in the AT-SPI tree, while this finding concerns finding and viewing them with the keyboard.

### Recommended task

Add a pinned, accessible **Field preview** destination in Results that scrolls to the local conductor section. Make the destination reachable by sequential Tab and activate it with Enter/Space. It should reveal the selected-conductor control and metric readout without changing sample, simulation, project, or ledger state.

Acceptance checks:

- From the Results top position, keyboard users can Tab to and activate the destination at 1000×700 and 1256×756 without stepping through the intervening charts and probe fields.
- The destination brings the preview heading, selected-conductor choice, all six metrics with units, and the complete model caveat into view or exposes an equally clear focused reading path.
- AT-SPI reports the destination’s role, name, action, focus, and selected radio state; selection and sample navigation remain keyboard-operable.
- Activating the destination, changing the local preview conductor, and navigating to a different retained sample leave design inputs and all cumulative energy-ledger entries unchanged.

## Checks that passed

- The one-hour run completed at 3600 s with 3600 retained reports. The UI identified the final sample and local-preview assumptions.
- Each metric tile included a visible value and unit; the parent accessible description included exact SI values and the model limits.
- The Outbound/Return preview radios expose selected state and descriptions. At 1000×700, Left selected Outbound and Space selected Return when the corresponding radio had focus.
- Previous changed the selected sample from 3600 to 3599 s. All eight accessible cumulative-ledger entries remained byte-for-byte equal, while the preview description updated the sample time.
- The project stayed `NEW PROJECT`; no design edit, project save, or ledger mutation occurred.

## Evidence

- [One-hour Results at 1000×700](one-hour-1000x700.png)
- [AT-SPI tree from the Results top position](atspi-1000x700.json)
- [Scroll counts, Tab sequence, state checks, and cleanup record](observations.txt)
- [Compact preview with all metrics and caveat](conductor-preview-1000x700-caveat.png)
- [Compact keyboard focus on the preview radio](keyboard-26-tab-preview-focus-1000x700.png)
- [Wide preview metrics](conductor-preview-1256x756.png)
- [Wide view after further scrolling through the caveat and profile note](conductor-preview-and-caveat-1256x756.png)
- [AT-SPI state, sample description, and unchanged ledger](keyboard-sample-atspi-1000x700.json)
- [AT-SPI tree at 1256×756](atspi-1256x756.json)
- [Exact scroll counts, Tab order, visible extents, and cleanup observations](observations.txt)

## Limits

Input used AT-SPI actions and Hyprland key injection; physical keyboard, pointer, and wheel/trackpad input were not tested. The screen-reader preference remained off, so spoken output and human intelligibility were not evaluated. This review did not test X11, display scaling above 1×, file save/reopen, or Orca.
