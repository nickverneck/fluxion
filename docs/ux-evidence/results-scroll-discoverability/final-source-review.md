# Results scroll discoverability — final source review

## Scope

Reviewed the final Results scrolling and keyboard focus changes in `prototypes/workbench-ui/src/main.rs`, including the follow-up guards for Home/End and focus transitions that skip unavailable controls. This is a source and automated-test review; no production code was edited and no native Wayland session was exercised here.

## Findings

- **Cancel enabled/disabled order is consistent with the rendered controls.** The simulation bar computes Cancel availability with `cancel_action_unavailable_reason` and passes `!can_cancel` to the shared action-button builder. Unavailable actions have no sequential tab index or key handler. `cancel_action_available()` in the Tab handler uses the same helper and the same worker/session state, so the focus model includes Cancel exactly when the button is enabled. The focus order is Single Step → Cancel → Absolute → Relative → Apply when Cancel is available, and Single Step → Absolute → Relative → Apply when it is not.
- **Tolerance controls are revealed for all entry paths.** The explicit Tab handlers set the Results scroll edge before calling `focus_prev` or `focus_next` on the known Results transitions. Separate focus subscriptions on Absolute, Relative, and Apply catch paths where disabled simulation actions are skipped, including reaching the tolerance panel from an earlier enabled control. These subscriptions are registered once in `Workbench::new` and detached so they remain active; GPUI's `Context::on_focus` stores a weak entity reference and removes the listener when that entity can no longer be updated. GPUI 1.25.203 dispatches focus listeners during frame refresh before paint. The fallback runs after the logical focus change but before that frame is presented, so native Wayland confirmation is still needed for the visible focus/scroll result.
- **Hidden Results content is guarded.** Home/End are accepted only when the event came from the Results tab and Results is currently selected. The tolerance focus subscriptions and explicit reveal helper also check the current Results selection. The Results scroll buttons are only rendered with the selected Results panel, and its wheel handler stops propagation.
- **Simulation and camera state stay outside the Results navigation path.** The new key and focus reveal helpers return only a Results scroll edge; their handlers update only `results_scroll` and notify the Workbench. The existing forward Tab transition from Results may separately reveal the next inspector control, but it does not alter simulation or camera state.
- **No remaining source correctness blocker found.** Offset clamping, disabled-button semantics, selected-view guards, and reveal routing are internally consistent. Automated tests remain helper-level: they do not dispatch actual GPUI Tab/Home/End events or verify the visible focus ring.

## Source anchors

- [Results focus and Home/End helpers](../../../prototypes/workbench-ui/src/main.rs#L160) — selected-state checks, supported targets, and edge choices.
- [Focus subscription registration](../../../prototypes/workbench-ui/src/main.rs#L4709) — callbacks for all three tolerance controls and their Results-selected guard.
- [Results tab key handler](../../../prototypes/workbench-ui/src/main.rs#L15520) — Home/End gating and explicit reveal before focus movement.
- [Cancel availability and simulation button](../../../prototypes/workbench-ui/src/main.rs#L4911) and [simulation bar](../../../prototypes/workbench-ui/src/main.rs#L16435) — shared availability rule and removal of unavailable actions from tab stops.
- [Focus fallback](../../../prototypes/workbench-ui/src/main.rs#L16663) — reveal for explicit Single Step/Cancel transitions before `focus_prev`/`focus_next`.

## Validation

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml results_ -- --nocapture` — 13 passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --no-fail-fast` — 210 passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.

## Remaining validation

Native Wayland review at 1000×700 and 1256×756 remains necessary to confirm wheel isolation, Home/End behavior, compact hint fit, and visible focus while both keyboard paths reveal the energy ledger and tolerance controls. Screen-reader announcements and actual assistive-technology behavior were not tested.
