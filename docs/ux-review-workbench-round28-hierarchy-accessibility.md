# Battery hierarchy shortcut accessibility — round 28

## Finding and change

This pass examined the pinned Battery action in the Design hierarchy against the exact pinned `bite-gpui` / GPUI 1.25.203 source. The earlier assumption that `.tab_index(-1)` alone excluded the action from sequential keyboard navigation was incorrect. GPUI's `Div::tab_index` sets `focusable = true`, stores the signed index, and sets `tab_stop = true` (`elements/div.rs:824–832`). The `TabStopMap` inserts that signed index into its ordered path and carries the `tab_stop` flag (`tab_stop.rs:77–90`); `next_inner` and `prev_inner` skip nodes only when that flag is false (`tab_stop.rs:135–143`). A negative index sorts before the ordinary zero/positive paths; it does not itself opt out of traversal.

The shortcut now applies `.tab_stop(false)` immediately after `.tab_index(-1)`. That is GPUI's supported way to preserve a focusable node while excluding it from sequential traversal (`elements/div.rs:813–821`). During layout, GPUI transfers `tab_stop` to the focus handle before applying its index (`elements/div.rs:2291–2307`), and `FocusHandle::tab_index` does not change the stop flag. `TabStopMap::next(None)` skips a non-stop first item; when advancing past the final item, `next` wraps through that same initial lookup (`tab_stop.rs:111–132`). Thus the shortcut is excluded both at traversal entry and wrap, while the hierarchy TreeItems keep their established order.

The Battery action retains its AccessKit semantics: ID `hierarchy-select-battery`, role `Button`, name “Select Battery”, description “Pointer shortcut to select Battery without scrolling. The hierarchy rows remain available below.”, and the existing click handler. GPUI emits an AccessKit `Click` action for click listeners and `Focus` for a focusable node (`elements/div.rs:3643–3648`). It has no selected or toggled state; selection is reported on the Battery TreeItem. GPUI also maps Enter/Space release on a focused clickable node to its click listener (`elements/div.rs:3065–3120`), so assistive-technology focus/action and keyboard activation can coexist with the normal Tab sequence. In ordinary keyboard traversal, the tree remains the route for choosing a role: Battery → Outbound → Return → Load.

The source API and `TabStopMap` behavior are now explicit in the UI policy constants and a focused test, `battery_shortcut_is_focusable_but_excluded_from_sequential_order`. It checks the `-1` focus index, false stop metadata, and unchanged role row order `[3, 4, 5, 6]`. GPUI's pinned `tab_stop::tests::test_tab_non_stop_filtering` independently covers skipping a `tab_stop(false)` handle.

## Native Wayland validation

The rebuilt app ran under Hyprland on native Wayland (`xwayland=false`) at 1000×700 on workspace 3. The original clients on workspaces 1 and 2 were left in place; workspace 2 was restored after the check. The post-fix real-key sequence was:

1. Initial focus: Battery TreeItem.
2. Tab: Outbound TreeItem.
3. Tab: Return TreeItem.
4. Tab: Load TreeItem.
5. Tab at the tree boundary: Fit scene button.

The shortcut remains visibly available in the pinned header while the Battery row remains reachable through the hierarchy. The earlier round-27 one-Tab observation after clicking the Battery action is not evidence of stop exclusion: it only showed which element followed that click-focused node. A longer automated scan exceeded the app process lifetime before a reliable native wrap-boundary observation could be captured, so the start/wrap exclusion conclusion here is based on the pinned `TabStopMap` implementation plus the stop metadata test, rather than a claimed visual capture of an invisible focus state.

### Follow-up boundary retest

A second native Wayland key check on workspace 3 confirmed the hierarchy entry and exit boundaries. The app was tiled across the 3840×2160 Hyprland output during this pass. Starting on the Battery TreeItem, Shift+Tab moved focus to the Library tab. Tab from Library returned to Battery, and the established tree order remained Battery → Outbound → Return → Load. Tab from Load moved to Fit scene; Shift+Tab from Fit scene returned to Load. Captures for the reverse entry, Library-to-Battery, and both scene-boundary transitions are in the evidence directory under `shift-tab-battery-to-library.png`, `tab-library-to-battery.png`, `tab-load-to-fit.png`, and `shift-tab-fit-to-load.png`.

The app exited before a full application-wide Tab wrap could be observed. A bounded detached relaunch attempt did not create a new workspace-3 client. The Battery shortcut was not pointer-activated in this pass, so Tab-after-pointer behavior also remains untested. The existing GPUI `TabStopMap` implementation and metadata test support exclusion at initial traversal and wrap, but this report does not claim those two live paths were observed. Workspace 2 was restored, and clients on workspaces 1 and 2 were left in place.

Screenshots of the post-fix initial focus and Tab sequence are in [round-28 evidence](ux-evidence/workbench-p1-11-hierarchy-accessibility/).

## Accessibility validation limits

`org.a11y.Bus` is present, but its `org.a11y.Status.IsEnabled` property was false. Neither `orca` nor `accerciser` is installed. GPUI only retains the current AccessKit tree after the platform requests accessibility activation, so this session could not inspect the live serialized tree through `Window::debug_a11y_tree_json`, nor dispatch a real AT-SPI Focus/Click action. The role/name/description/actions above are verified from the app source and GPUI's pinned implementation; screen-reader discovery, announcements, and action delivery remain unverified. Do not mark P1 #11 complete.

## Validation results

- `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — 94 passed.
- `cargo +1.97.1 check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` — passed.
- `cargo +1.97.1 clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.
- `cargo +1.97.1 fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` and `git diff --check` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml battery_shortcut_is_focusable_but_excluded_from_sequential_order` — 1 passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- Follow-up focus-boundary retest reran `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` — 94 passed.
- Native Wayland real-key Tab sequence — Battery → Outbound → Return → Load → Fit scene.
- Orca/Accerciser and live AT-SPI tree/action validation — unavailable in this environment.

## Independent reviews and follow-up

The fresh independent code review passed with one non-blocking test-scope note: the new test checks the policy constants and row order but does not construct a rendered Div/TabStopMap. The reviewer confirmed the fix against the exact GPUI source and its TabStopMap tests.

The separate [Wayland UX check](ux-review-workbench-round28-focus-critic.md) independently observed the Battery→Outbound→Return→Load→Fit scene sequence and reverse traversal to Return without a Battery shortcut focus ring. The follow-up above verifies Shift+Tab from Battery to Library and both directions across the Load/Fit scene boundary. A fresh [independent retest](ux-review-workbench-round28-p1-11-independent-retest.md), rebuilt from current source, reproduced those boundaries and found that selected and keyboard-focused hierarchy rows share a teal outline with only a one-pixel thickness difference; a stronger second focus cue is added to P1 #11. Full Tab-cycle wrap, Tab after pointer-activating the shortcut, and real screen-reader discovery and Focus/Click action validation remain open under P1 #11.
