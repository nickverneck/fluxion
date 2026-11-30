# Hierarchy selection and keyboard focus — round 29

Date: 2026-11-30

## Change

Hierarchy selection and keyboard focus now have separate visual cues. Selection retains its teal outline and selected-row background. Keyboard focus adds a narrow gold inset marker. An unselected focused row also uses a cool background tint and blue outline. When the selected row itself has focus, its teal selection styling stays in place and the gold marker is added.

The focused role continues to come from the existing GPUI focus handles and keyboard-focus state. Tab and arrow behavior, project selection, and the Battery shortcut's `.tab_stop(false)` setting are unchanged.

## Automated validation

Added `hierarchy_row_style_keeps_selection_and_keyboard_focus_distinct`, covering no state, pointer selection only, focus only, and selection plus focus. The existing regression for the Battery shortcut's sequential Tab exclusion remains in place.

- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — 95 passed.
- `cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — passed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --quiet -- -D warnings` — passed.
- `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — passed; this build was used for the captures below.

## Native Wayland review

Tested the rebuilt prototype as a native Wayland client under Hyprland at client sizes 1000×700 and 1256×756. Pointer input came from a temporary uinput virtual pointer; no physical mouse or trackpad was available. The project was not saved and the clipboard was not used.

At both sizes, pointer-selected Battery has the teal selected treatment without a gold hierarchy-focus marker. Keyboard-focused Battery retains the teal selection and adds the gold marker. After Tab moves focus to Outbound, the inspector continues to identify Battery as selected while Outbound receives the blue focus outline and gold marker. At 1256×756, the Battery and Outbound rows are simultaneously visible in the final comparison. At 1000×700, the compact hierarchy scrolls the focused Outbound row into view and Battery's row moves above the visible tree area; the Battery selection remains visible in the inspector.

Evidence:

- [1000×700 initial focus](ux-evidence/workbench-round29-focus-distinction/01-compact-initial-1000x700.png)
- [1000×700 pointer-selected Battery](ux-evidence/workbench-round29-focus-distinction/02-pointer-selected-battery-1000x700.png)
- [1000×700 keyboard-focused Battery](ux-evidence/workbench-round29-focus-distinction/03-keyboard-focused-battery-1000x700.png)
- [1000×700 focused Outbound, Battery selected](ux-evidence/workbench-round29-focus-distinction/04-keyboard-focused-outbound-battery-selected-1000x700.png)
- [1256×756 initial focus](ux-evidence/workbench-round29-focus-distinction/05-initial-battery-focused-1256x756.png)
- [1256×756 pointer-selected Battery](ux-evidence/workbench-round29-focus-distinction/06-pointer-selected-battery-1256x756.png)
- [1256×756 keyboard-focused Battery](ux-evidence/workbench-round29-focus-distinction/07-keyboard-focused-battery-1256x756.png)
- [1256×756 focused Outbound, Battery selected](ux-evidence/workbench-round29-focus-distinction/08-keyboard-focused-outbound-battery-selected-1256x756.png)

This is a visual and keyboard-input check only. Orca/AT-SPI behavior, full Tab-cycle wrap, and Tab immediately after pointer-activating the Battery shortcut remain unverified; P1 #11 stays open.

## Cleanup

The test client and temporary virtual pointer were closed, workspace 2 was restored as active, and the existing workspace-1 and workspace-2 clients were left in place. No project was saved and the clipboard was untouched.
