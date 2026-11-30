# Workbench wire inspector keyboard focus — round 25

## Scope

P1 #31 fixes keyboard focus visibility for the scrollable wire inspector. The prototype gives the copper/aluminum material controls and wire fields explicit focus handles, but GPUI does not scroll a clipped control into view when `focus_next` or `focus_prev` changes focus. This review covers Outbound with a fresh model, then both a fresh no-result session and a completed one-hour result.

The fix associates scroll anchors with the material and five numeric rows. Before moving focus, Tab/Shift+Tab reveals the target row only when traversal crosses into a different row. Input and Apply share an anchor, so focus changes within a row do not move the scroll position. The first material row is revealed at the actual entry stops: Single Step (#24) when no result/session exists and Results (#30) after results exist. The anchor uses the same next-frame repaint notification already used by the Library fix. Traversal beyond the last Apply and Shift+Tab before Copper still use the existing GPUI focus navigation.

## Native Wayland validation

Validated under Hyprland 0.57.2 on the native Wayland path (`xwayland=false`), using real evdev keyboard events, at 1000×700 and 1256×756. The temporary workbench ran only on workspace 3; workspace 2 remained active for the user's existing Chrome clients during the test. The app and temporary input helpers were closed afterward, workspace 2 was restored, and the clipboard was not read or changed.

At both sizes, Outbound was selected and the inspector was first scrolled to its lower content with a pointer wheel event. In the fresh state, Tab from Single Step revealed Copper immediately with the full cyan focus outline. Subsequent Tab and Shift+Tab reached Copper, Aluminum, AWG input/Apply, length input/Apply, initial-temperature input/Apply, shared ambient input/Apply, and convection input/Apply in order. Each control was inspected after a two-second settle; each focus outline was fully within the inspector. Scrolling occurred at row boundaries and stayed still between an input and its Apply button.

At 1000×700, Shift+Tab from Copper returned to the preceding Single Step control; Tab from the final convection Apply continued through normal global focus traversal. At 1256×756, the same fresh-state entry, lower-row focus, reverse traversal, and boundary behavior passed. A 3600-second simulation then completed with 3600 retained reports. With the Results view active and the inspector scrolled down, Tab from Results revealed Copper; traversal reached convection Apply, and Shift+Tab returned through the wire controls to the Results tab. The result-entry and both boundary screenshots are included below.

The wide-short layout still clips the Design hierarchy rows in this run. This is the separately tracked P1 #32 issue and is not changed here.

## Evidence

Screenshots are cropped to the full client window and show controls after a two-second settle.

- 1000×700 scrolled starting state: [01](ux-evidence/workbench-round25/01-before-tab-inspector-scrolled.png)
- 1000×700 full forward traversal: [Copper](ux-evidence/workbench-round25/02-copper-forward-1000x700.png), [Aluminum](ux-evidence/workbench-round25/03-aluminum-forward-1000x700.png), [AWG](ux-evidence/workbench-round25/04-awg-input-forward-1000x700.png), [AWG Apply](ux-evidence/workbench-round25/05-awg-apply-forward-1000x700.png), [length](ux-evidence/workbench-round25/06-length-input-forward-1000x700.png), [length Apply](ux-evidence/workbench-round25/07-length-apply-forward-1000x700.png), [initial temperature](ux-evidence/workbench-round25/08-initial-temperature-input-forward-1000x700.png), [initial temperature Apply](ux-evidence/workbench-round25/09-initial-temperature-apply-forward-1000x700.png), [ambient](ux-evidence/workbench-round25/10-ambient-temperature-input-forward-1000x700.png), [ambient Apply](ux-evidence/workbench-round25/11-ambient-temperature-apply-forward-1000x700.png), [convection](ux-evidence/workbench-round25/12-convection-input-forward-1000x700.png), [convection Apply](ux-evidence/workbench-round25/13-convection-apply-forward-1000x700.png).
- 1000×700 reverse traversal and Shift+Tab exit: [reverse screenshots 14–25](ux-evidence/workbench-round25/).
- 1256×756 fresh entry, lower row, and reverse traversal: [scrolled start](ux-evidence/workbench-round25/26-before-tab-inspector-scrolled-1256x756.png), [Copper](ux-evidence/workbench-round25/27-copper-forward-1256x756.png), [convection Apply](ux-evidence/workbench-round25/28-convection-apply-forward-1256x756.png), [reverse screenshots 29–40](ux-evidence/workbench-round25/).
- 1256×756 completed-result entry and exit: [scrolled start](ux-evidence/workbench-round25/41-before-results-tab-entry-1256x756.png), [Copper after Tab from Results](ux-evidence/workbench-round25/42-copper-entry-via-results-tab-1256x756.png), [convection Apply](ux-evidence/workbench-round25/43-convection-apply-via-results-forward-1256x756.png), [Shift+Tab back to Results](ux-evidence/workbench-round25/44-boundary-shift-tab-to-results-1256x756.png), and [Tab beyond final Apply](ux-evidence/workbench-round25/45-forward-boundary-from-convection-apply-1256x756.png).

## Automated validation

The focused helper test checks forward and reverse stop order, row reveal transitions, within-row no-scroll transitions, and both inspector boundaries. Existing model tests continue to cover invalid edit atomicity, result preservation for invalid/no-op edits, and changed-edit result reset at `t=0`; this focus change does not alter editing or Apply behavior.

All commands passed with Rust 1.97.1:

- `cargo +1.97.1 test --workspace --quiet` — 82 passed.
- `cargo +1.97.1 check --workspace --all-targets` — passed.
- `cargo +1.97.1 clippy --workspace --all-targets -- -D warnings` — passed.
- `cargo +1.97.1 fmt --all -- --check` — passed.
- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — 91 passed.
- `cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` — passed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.
- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.
