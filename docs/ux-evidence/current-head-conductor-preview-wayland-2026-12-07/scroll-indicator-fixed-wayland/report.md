# Results scroll indicator: corrected native Wayland retest

**Verdict: passed; P3 #56 is complete.** The corrected frame refresh keeps the pinned Results position indicator and scroll buttons synchronized after all tested Field activations at both supported window sizes.

## Environment and run

- Tested the current working tree at `f3b298d` on Hyprland 0.57.2, native Wayland (`xwayland=false`), scale 1, 3840×2160. The build included the uncommitted refresh change in `prototypes/workbench-ui/src/main.rs`.
- Temporarily enabled toolkit accessibility and AT-SPI. The screen-reader preference stayed off.
- Ran the read-only one-hour demo once. It completed at 3600 s with 3600 reports; the selected sample was `Sample 3600 of 3600 · t = 3600 s`.
- At 1000×700 and 1256×756, activated Field from Results top using evdev Enter, evdev Space, an evdev pointer click, and the Field button’s real AT-SPI `click` action.

## Results

For all eight size/input combinations, the immediate snapshot, the snapshot about one second later with no intervening input, and the snapshot after another 3.3 seconds idle showed:

- `Results scroll position: middle`.
- Results Up enabled; Results Down enabled because more content follows the preview.
- `Outbound conductor preview, selected` still selected and focused.
- The six metric tiles and full model caveat remained within the visible Results area. At 1000×700 the caveat bounds were `[185, 374, 584, 76]`; at 1256×756 they were `[253, 374, 694, 76]`.

Process CPU stayed nearly idle during each 3.3-second no-input interval: seven intervals used one CPU tick and AT-SPI at 1256×756 used two ticks (0.30–0.61% of one core). No redraw loop was observed.

The selected sample, project title and four-row component hierarchy, run status/completion, final summary, and all eight cumulative ledger values matched their pre-activation values in all 24 post-activation snapshots; see [state-comparison.json](state-comparison.json). The ledger retained eight rows and the same exact joule values throughout.

An initial evdev pointer movement stopped short and did not activate Field. After calibrating the relative movement to the button, pointer activation passed at both sizes; the successful clicks and positions are recorded in [input-log.jsonl](input-log.jsonl).

## Cleanup

Closed the Workbench without saving. Restored the original workspace, cursor `(353,295)`, toolkit accessibility setting, AT-SPI `IsEnabled` flag, and screen-reader preference. The original Ghostty and Chrome windows, monitor geometry/scale/refresh, and Hyprland config hash match the before snapshot; all cleanup checks pass in [cleanup-comparison.json](cleanup-comparison.json). No project was saved.

## Evidence

- [1000×700 Enter](enter-immediate-1000.png), [Space](space-1000-immediate.png), [pointer](pointer-1000-immediate.png), [AT-SPI](atspi-1000-immediate.png).
- [1256×756 Enter](enter-1256-immediate.png), [Space](space-1256-immediate.png), [pointer](pointer-1256-immediate.png), [AT-SPI](atspi-1256-immediate.png).
- Each path has JSON snapshots for immediate, +1 s, and idle states, plus a checks summary. [Before/after environment](before.json), [after cleanup](after.json), [state comparison](state-comparison.json), and [input log](input-log.jsonl) preserve the detailed evidence.
- [SHA256SUMS.txt](SHA256SUMS.txt) contains checksums for this report, snapshots, screenshots, scripts, and comparison files.

Screen-reader speech output was not evaluated. This retest exercises the pinned GPUI/AccessKit AT-SPI action bridge on this Hyprland session.
