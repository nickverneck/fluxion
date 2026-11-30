# Workbench hierarchy overflow discoverability — round 27

## Change

The Design hierarchy now has a fixed header outside its scroll viewport. It keeps the `Hierarchy` label, role count, `Scroll for roles` cue, and `Tab · ↑/↓ · Enter/Space` instruction visible while the four physical roles scroll underneath it. A pinned `Battery` button provides a direct pointer path when Battery has moved out of view after another role is selected. The button uses the same selection and scroll-anchor code as the Battery tree row. It is excluded from sequential Tab order, so the established tree focus order remains unchanged for keyboard users.

At short window heights, the left Project form and sidebar spacing use the compact layout even when the width is wide. This leaves a usable tree viewport at 1256×756. At 1000×700 the existing narrow layout remains active.

## Native Wayland checks

The final source was run on Hyprland 0.57.2 with the workbench on workspace 3. The window client origin was (40, 40) on a 3840×2160 display. Workspace 2 and its existing clients were left untouched. Screenshots below are cropped to the client area.

- **1000×700:** the pinned label, scroll cue, Battery action, and keyboard instructions remain visible. A pointer click selected Outbound; the inspector showed `Outbound wire` and the selected row was fully revealed. Battery was then outside the visible rows. Clicking the pinned Battery action changed the inspector to `Battery` and brought the Battery row back into view. See [initial](ux-evidence/workbench-round27-design-overflow-1000x700-initial.png), [Outbound selected](ux-evidence/workbench-round27-design-overflow-1000x700-outbound-selected.png), and [Battery selected from the pinned action](ux-evidence/workbench-round27-design-overflow-1000x700-battery-shortcut-selected.png).
- **1256×756:** the compact Project form leaves two complete roles and part of Return visible. After selecting Outbound, Battery moves outside the rows; the pinned action still selects Battery and restores its row. The label and both instructions stay visible throughout. See [initial](ux-evidence/workbench-round27-design-overflow-1256x756-initial.png), [Outbound selected](ux-evidence/workbench-round27-design-overflow-1256x756-outbound-selected.png), and [Battery selected from the pinned action](ux-evidence/workbench-round27-design-overflow-1256x756-battery-shortcut-selected.png).
- **1256×1000 regression:** all four hierarchy rows fit. The pinned heading and keyboard instruction remain, while the overflow-only scroll cue and Battery shortcut are hidden. See [the tall layout](ux-evidence/workbench-round27-design-overflow-1256x1000.png).

Pointer selection used a temporary evdev virtual mouse with relative movement and button events. The selected role was confirmed from the inspector title in the before/after captures; screenshots named `*-battery-shortcut-selected` show Battery after Outbound had been selected. The pinned control is a pointer shortcut and is not part of sequential keyboard navigation. Existing tree focus and Tab routing tests are unchanged.

## Scroll-input limitation

Wheel motion was not validated in this round. The host exposed no physical mouse in `/proc/bus/input/devices`. Synthetic evdev wheel events (including low-resolution `REL_WHEEL` with `SYN_REPORT`) and a wlr virtual-pointer sequence (`axis_source`, vertical `axis`/`axis_discrete`, and `frame`) did not move the hierarchy or a known-scrollable Properties panel. The Properties before/after crop had no changed pixels, indicating the injection path did not establish that the application received a wheel event. This is not evidence that hierarchy scrolling is broken. The scroll viewport remains attached to the existing `hierarchy_scroll` handle; previous successful wheel behavior is documented in [round 26](ux-review-workbench-round26-hierarchy.md). The independent [round-27 UX critic](ux-review-workbench-round27-hierarchy-critic.md) also could not validate physical wheel input and recommends P2 #15 for a real mouse/trackpad check.

## Validation

With Rust 1.97.1:

- `cargo +1.97.1 test --workspace --quiet` — 82 passed.
- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — 93 passed.
- `cargo +1.97.1 check --workspace --all-targets` and `cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` — passed.
- Strict Clippy for the workspace and the prototype (`--all-targets -- -D warnings`) — passed.
- `cargo +1.97.1 fmt --all -- --check` and prototype formatting check — passed.
- `git diff --check` — passed.

The fresh independent code review found no blocking source issue. The separate [UX critique](ux-review-workbench-round27-hierarchy-critic.md) confirmed the Outbound→Battery pointer transition at both short sizes and the tall regression; it recommends follow-up validation of physical wheel input and assistive-technology access. That critic did not independently recheck Library/Design switching or hierarchy arrow navigation.
