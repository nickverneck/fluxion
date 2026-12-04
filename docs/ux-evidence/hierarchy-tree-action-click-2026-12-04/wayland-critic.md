# Native Wayland critic: hierarchy TreeItem activation

**Date:** 2026-12-04

**Platform:** Hyprland 0.57.2, native Wayland, 3840×2160 display at scale 1

**Workbench:** freshly built `electrocad-workbench-prototype`; critic PID 271987 on workspace 4

**Result:** passed the direct AccessKit action, visible/offscreen reveal, selection, pointer, keyboard, and dirty-route-draft acceptance paths. No source or backlog files were changed.

## Safety and setup

Built the current workbench with `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` (passed). Enabled AT-SPI for this test, started a separate process on workspace 4, and left the pre-existing unsaved PID 259162 on workspace 3 untouched. It remained alive at `[100, 100]`, size `1256×756`, both before and after the checks. The initial environment and final cleanup state are recorded in [`live/environment-before.json`](live/environment-before.json) and [`live/cleanup.json`](live/cleanup.json).

AT-SPI was restored to `false`; toolkit accessibility was restored to its original `true` value and screen-reader mode remained `false`. Workspace 2 was restored. The critic-owned PID 271987 was closed without saving its temporary test project or route draft.

## Results exercised

At 1256×756, the default project completed its one-hour simulation as **Run #1**. The same result remained installed while resizing to 1000×700. The accessible results showed 3600 retained reports over 1–3600 s, current-chart range 1.89–2.09 A, terminal/load range 47.8–47.84 V, wire-temperature range 24.99–25.34 °C, and sample 3600/3600. The footer showed complete at 3600 s, 1.992 A, 47.841 V, 90.04% SOC, 25.33/25.33 °C, and residual −2.976e−8 J with no tolerance limit. Screenshots: [`results-before-1256x756.png`](live/results-before-1256x756.png) and [`results-before-1000x700.png`](live/results-before-1000x700.png); accessible snapshot: [`baseline-after-run.json`](live/baseline-after-run.json).

For the dirty-draft path, loaded the existing 70-point outbound-route UX fixture into the critic process and completed **Run #2** in 0.644 s wall time for 3600 simulated seconds. Its result showed 3600 reports, sample 3600/3600, complete at 3600 s, 4.714 A, 47.623 V, 76.43% SOC, 26.84/26.84 °C, and residual 1.922e−9 J. The final energy ledger was inspected at the bottom of Results: battery chemical decrease `8.146633e5 J`, battery internal-resistance heat `6.401199e3 J`, load energy `8.001499e5 J`, aggregate wire stored heat `3.959938e2 J`, net wire-to-ambient convection `7.716220e3 J`, and numerical residual `1.921762e−9 J`. No residual tolerance was applied. Evidence: [`v3-run-before-route-draft.json`](live/v3-run-before-route-draft.json), [`v3-results-ledger-bottom-1256x756.png`](live/v3-results-ledger-bottom-1256x756.png), and [`v3-results-ledger-bottom.json`](live/v3-results-ledger-bottom.json).

## Activation results

Each activation path was exercised once at each window size. After every action, Load became the selected/focused tree item, its resistance property was shown, and the installed result remained unchanged. The comparison covers all three chart/report labels, sample 3600/3600, completion status, and (in the later V3 run) the detailed ledger/residual.

| Path | 1000×700 | 1256×756 |
|---|---|---|
| Offscreen AccessKit `Action.Click` | Returned `true`; selected and focused Load and scrolled the clipped row into view. [`log`](live/offscreen-load-action.json), [`screenshot`](live/after-offscreen-load-action-1000x700.png) | Returned `true`; selected and focused Load and revealed the clipped row. [`log`](live/offscreen-load-action-1256.json), [`screenshot`](live/after-offscreen-load-action-1256x756.png) |
| Visible, already-focused AccessKit `Action.Click` | Load was focused while Battery remained selected; action selected Load and displayed Load resistance. [`log`](live/visible-focused-load-action.json), [`screenshot`](live/after-visible-focused-load-action-1000x700.png) | Same result with Load visible and focused before action. [`log`](live/visible-focused-load-action-1256.json), [`screenshot`](live/after-visible-focused-load-action-1256x756.png) |
| Pointer click | Selected Load. Injected through Hyprland cursor movement and `mouse:272`; this was **synthetic**, not physical mouse input. [`log`](live/hyprland-pointer-click-load.json), [`screenshot`](live/after-hyprland-pointer-click-load-1000x700.png) | Selected Load. Same injected pointer method, not physical input. [`log`](live/hyprland-pointer-click-load-1256.json), [`screenshot`](live/after-hyprland-pointer-click-load-1256x756.png) |
| Enter | Selected Load through the existing keyboard activation path. Key was injected to the target window. [`log`](live/enter-load.json), [`screenshot`](live/after-enter-load-1000x700.png) | Selected Load through the existing keyboard activation path. [`log`](live/keyboard-load-1256.json), [`screenshot`](live/after-return-load-1256x756.png) |
| Space | Selected Load through the existing keyboard activation path. Key was injected to the target window. [`log`](live/space-load.json), [`screenshot`](live/after-space-load-1000x700.png) | Selected Load through the existing keyboard activation path. [`log`](live/keyboard-load-1256.json), [`screenshot`](live/after-space-load-1256x756.png) |

For both sizes, the initially clipped Load row was visually outside the hierarchy viewport; after the action, it was visible and the property inspector showed Load resistance. The row still carried AT-SPI's `showing` state while visually clipped, so that state alone did not reliably indicate viewport clipping. A preliminary `Atspi.generate_mouse_event` call returned true but did not move the cursor or activate Load; the successful pointer validation used Hyprland's injected mouse input instead. There was no physical pointer or physical keyboard input in this run.

## Dirty route-coordinate draft guard

Loaded fixture [`70-point-outbound-route.json`](../selected-point-context-wayland-2026-12-01/70-point-outbound-route.json), selected Outbound, and changed point 1's X draft from 0 m to 1 m without applying it. Invoked AccessKit `Action.Click` once on `Load: 10.00 Ω resistive`.

The action returned `true`, but Load did **not** become selected. Outbound remained selected, the X=1 m draft remained unapplied, and the existing Results stayed intact. The confirmation message explained that Discard would continue to Load and Keep editing would preserve the values; focus moved to **Discard route-coordinate draft and continue**, with **Keep editing route-coordinate draft** exposed alongside it. Evidence is in [`dirty-draft-load-click.json`](live/dirty-draft-load-click.json) and [`dirty-route-draft-load-confirmation-1256x756.png`](live/dirty-route-draft-load-confirmation-1256x756.png).

Selected **Keep editing route-coordinate draft** once. It returned true; Outbound stayed selected, the X=1 m draft remained visible and marked “Draft not applied,” and Run #2's chart, sample, completion, and ledger remained unchanged. No route was applied and nothing was saved. Evidence: [`dirty-draft-keep-editing.json`](live/dirty-draft-keep-editing.json) and [`dirty-route-draft-kept-editing-1256x756.png`](live/dirty-route-draft-kept-editing-1256x756.png).

## Conclusion

The native Wayland/AT-SPI action selected and revealed Load both when clipped and when already visible/focused, while all successful activation methods preserved completed results. The dirty-draft guard correctly deferred selection and focused its confirmation controls; choosing Keep editing retained the draft and completed result without saving. The independent native acceptance checks pass. Pointer/keyboard input was injected, so this run does not establish behavior with physical devices.
