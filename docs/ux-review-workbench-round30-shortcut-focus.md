# Battery shortcut focus continuity — round 30

Date: 2026-11-30

## Change

Pointer activation of the pinned Battery shortcut now selects Battery, reveals
its hierarchy row, and transfers keyboard focus to Battery's existing TreeItem
focus handle. The row's gold focus marker remains visible after the click, and
the existing Tab handler then advances to Outbound. The shortcut itself still
uses `.tab_stop(false)`, so it does not add a sequential Tab stop. Its
accessible description now reflects that activation reveals the row.

## Automated validation

The existing pointer-only shortcut regression now also asserts that the
shortcut target is Battery and that the next sequential tree target is
Outbound.

- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — 95 passed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --quiet -- -D warnings` — passed.
- `cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — passed.
- `./prototypes/workbench-ui/run.sh` — rebuilt and launched the native Wayland client successfully.

## Native Wayland validation

Tested the rebuilt native Wayland client under Hyprland 0.57.2 at client sizes
1000×700 and 1256×756. At each size, I pointer-selected Outbound, then clicked
the pinned Battery shortcut. The inspector changed to Battery and its hierarchy
row displayed both the persistent selected styling and the gold keyboard-focus
bar. Tab then moved focus to Outbound while Battery remained selected in the
inspector.

After activating the shortcut, Shift+Tab moved to the Library tab at both
sizes. At 1256×756, the reverse path from Outbound reached Battery, then the
Library tab. This confirms the shortcut is not an extra sequential stop and
that its pointer action leaves focus at the Battery tree row. The visible
focused row remains revealed at both window sizes.

Evidence:

- [Initial Battery focus at 1000×700](ux-evidence/workbench-round30-focus-continuity/01-initial-battery-focused-1000x700.png)
- [Battery row focused after shortcut at 1000×700](ux-evidence/workbench-round30-focus-continuity/02-battery-shortcut-returns-focus-to-battery-1000x700.png)
- [Tab reaches Outbound at 1000×700](ux-evidence/workbench-round30-focus-continuity/03-tab-after-shortcut-focuses-outbound-1000x700.png)
- [Shift+Tab reaches Library after shortcut at 1000×700](ux-evidence/workbench-round30-focus-continuity/13-shift-tab-after-shortcut-goes-library-1000x700.png)
- [Outbound selected before shortcut at 1256×756](ux-evidence/workbench-round30-focus-continuity/05-outbound-pointer-selected-before-shortcut-1256x756.png)
- [Battery row focused after shortcut at 1256×756](ux-evidence/workbench-round30-focus-continuity/06-battery-shortcut-focuses-battery-1256x756.png)
- [Tab reaches Outbound at 1256×756](ux-evidence/workbench-round30-focus-continuity/07-tab-after-shortcut-targets-outbound-1256x756.png)
- [Shift+Tab returns to Battery at 1256×756](ux-evidence/workbench-round30-focus-continuity/08-shift-tab-after-outbound-returns-battery-1256x756.png)
- [Shift+Tab from Battery reaches Library at 1256×756](ux-evidence/workbench-round30-focus-continuity/09-shift-tab-from-battery-goes-library-1256x756.png)

Input used a temporary uinput keyboard and pointer; no physical mouse or
trackpad was available. This pass did not test screen-reader announcements,
full-cycle Tab wrap, or high-DPI transitions. Independent code review found
no blockers, and the fresh round-30 UX critique passed.

## Cleanup

The test client and temporary uinput device were closed, workspace 2 was
restored, and clients on workspaces 1 and 2 were left in place. The older
workbench process was left running and untouched. No project was saved and the
clipboard was not used.
