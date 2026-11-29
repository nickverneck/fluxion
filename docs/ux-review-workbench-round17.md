# Workbench UX review: round 17

## Scope and setup

Reviewed the shared ambient temperature, per-conductor initial temperature, and shared convection controls in the current worktree. Built/launched the prototype on Xvfb with managed i3, using Mesa's software-rendering path. The Xvfb root was 1600×1000; the app was resized to the established **1000×700 client layout**. This was an interaction and layout check, not a GPU performance or native compositor review.

The first `:117` launch did not keep a usable window-manager session. A fresh foreground `:118` session with `-noreset` produced stable captures and accepted several input events, then the Xvfb/app session exited during the next interaction. I stopped retries after that bounded attempt. The partial findings below are only from valid captures made before shutdown.

## Results

**Pass at 1000×700: wire thermal controls are reachable by inspector scroll.** Selecting Outbound and scrolling the Properties panel showed `Initial temperature` with `°C`, `Shared ambient temperature` with `°C`, and `Shared convection coefficient` with `W/(m²·K)`. The shared field label distinguishes those settings from the per-wire initial temperature. The helper copy beginning `Applied to both lumped wire...` was at the lower edge of the visible panel; its full text was not captured in this partial pass. The static convection summary row is absent, so convection is presented as an editable field rather than duplicated as a summary value.

**Pass: per-conductor initial temperature remains separate.** On the Outbound inspector, Ctrl+A, `40`, then Enter changed initial temperature from 25 °C to 40 °C. The status reported `Outbound wire initial temperature updated · next run starts at t = 0 s`. After selecting Return, its initial temperature remained 25 °C.

**Pass: ambient temperature is shared across selection.** On Outbound, Ctrl+A, `30`, then Enter changed the ambient value from 25 °C to 30 °C and displayed `Shared ambient temperature updated · next run starts at t = 0 s`. On Return, the shared field still showed 30 °C while the Return initial temperature remained 25 °C. This confirms the visible draft/model value is shared while initial temperatures are per-conductor.

**Convection editing itself remains unverified live.** The Return inspector visibly showed the shared coefficient at 10 W/(m²·K), but I did not complete applying zero or an invalid value before the session exited. I therefore make no live claim about its validation message, stale-result behavior, cross-selection persistence, or effect on a Workbench run. The automated test suite separately covers the zero-coefficient cooling response.

## Screenshots

Temporary direct-window evidence is under `/tmp`:

- `/tmp/electrocad-ux17-initial-1000x700.png` — initial app capture before selecting a wire.
- `/tmp/electrocad-ux17-wire-editor-1000x700.png` — Outbound selected, inspector scrolled to show the thermal controls and units.
- `/tmp/electrocad-ux17-outbound-initial-40.png` — Outbound initial temperature applied as 40 °C and t=0 restart status.
- `/tmp/electrocad-ux17-ambient-30-outbound.png` — shared ambient applied as 30 °C from Outbound.
- `/tmp/electrocad-ux17-return-selection.png` — Return selected, showing its independent 25 °C initial temperature and the shared 30 °C ambient value.

## Limits and follow-up

This round did not complete a 1256×756 layout check, convection Apply/invalid/zero interactions, invalid Aluminum temperature feedback, active-worker locking, or a post-edit simulation run. Native Wayland, high-DPI scaling, a screen reader, and hardware-GPU behavior were not tested. These omissions reflect the bounded Xvfb session, not evidence of an application defect. Revisit the convection Apply path and wider layout in a later stable session.
