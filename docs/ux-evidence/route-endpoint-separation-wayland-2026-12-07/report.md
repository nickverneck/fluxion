# Route endpoint point-separation native Wayland review

**Result:** The new point-separation rows rendered and remained readable at the requested 1000×700 and 1256×756 client sizes. Both outbound and return start/end values were observed. A zero-distance endpoint was visibly labeled `0 m`; the scope note says that zero separation does not prove physical contact. The missing-attachment state showed both `No symbolic association` and `Unavailable`.

## Runtime and evidence identity

- Source revision: `ea604a26c4154132b655a3a813d8b69b12609b3e`.
- Workbench: freshly built with `cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml --bin electrocad-workbench-prototype`.
- Toolchain: Rust/Cargo 1.97.1.
- Executable: `target/workbench-ui/debug/electrocad-workbench-prototype`; SHA-256 in [`binary.sha256`](binary.sha256).
- Relevant source file hashes are in [`source-files.sha256`](source-files.sha256).
- Hyprland 0.57.2, native Wayland, `WAYLAND_DISPLAY=wayland-1`, `DISPLAY` unset for the reviewed process. The compositor reported `xwayland=false` at both sizes.
- The tested V5 fixture is [`fixture-all-anchors-v5.json`](fixture-all-anchors-v5.json). It is a disposable copy, and its before/after hashes match.
- The complete injected-input sequence and compositor actions are in [`input-log.jsonl`](input-log.jsonl). Window screenshots and state snapshots are in this directory.

## Measured values

The fixture uses independent, explicit route-to-terminal attachments and saved terminal anchor points:

| Endpoint | Expected point separation | 1000×700 | 1256×756 |
|---|---:|---|---|
| Outbound start | 0.13 m | Visible as 13 cm | Visible as 13 cm |
| Outbound end | 0 m | Visible as 0 m | Visible as 0 m |
| Return start | 0.30 m | Visible as 30 cm | Visible as 30 cm |
| Return end | 0.40 m | Visible as 40 cm | Visible as 40 cm |

Compact captures: [Outbound start](outbound-associations-1000x700.png), [Outbound end](outbound-end-separation-1000x700.png), [Return start](return-compact-up-1000x700.png), and [Return end](return-end-separation-1000x700.png).

Wide captures: [Outbound values](outbound-wide-separation-1256x756.png), [Outbound scope note and start value](outbound-wide-caveat-1256x756.png), [Return start](return-wide-start-status-1256x756.png), and [Return end](return-wide-current-scroll-1256x756.png).

At 1256×756, the complete visible scope note states that this is point separation only and does not validate contact, connectivity, current direction, or terminal surfaces; it also says zero separation does not imply physical contact. At 1000×700, the scope note and endpoint rows are reached through Properties scrolling and cannot all be shown in one capture. The display label stays concise (`point separation` plus the formatted value), while the caveat is a separate paragraph in the same inspector section.

## Unavailable state and observable accessibility

I removed the Outbound start symbolic attachment from the unsaved disposable project. The live inspector showed `No symbolic association` and `Start point separation Unavailable`; see [the native capture](outbound-start-attachment-removed-1256x756.png). No project was saved.

The source assigns each row AccessKit `Status` role, an accessible name of the form “Outbound route start point separation: 13 cm,” and a detailed accessible description containing the full SI value or unavailable reason plus the scope caveat. Those are source-level observations only: this run did not expose an AT-SPI tree, and I did not test Orca or spoken output. The missing-terminal-anchor case was not separately exercised in the native UI; the existing TestPlatform/source coverage is the evidence for that case.

## Simulation and edit-state limits

A one-second disposable run completed and showed one retained report; see [the run capture](one-second-run-before-anchor-change-1256x756.png). I did not edit a route point or terminal anchor in this native pass. Route-edit result invalidation, preservation of run results after terminal-anchor-only changes, and the missing-anchor unavailable reason remain TestPlatform/source-verified, not native-screen-verified.

## UX findings

No blocking layout or selection issue was observed. The endpoint rows are reachable at both sizes, though the compact inspector requires substantial scrolling.

Recommended follow-up backlog task: display a short reason inline beside `Unavailable` for an attached terminal that lacks an anchor, such as “No saved terminal point.” The visible missing-attachment case explains itself with `No symbolic association`, but the missing-anchor status has no corresponding visible explanation in the current row; its reason currently lives in the accessible description. Consider keeping the compact scope caveat closer to the result rows as part of that refinement.

## Restoration

The reviewed process had exited before the final cleanup snapshots were taken; its exit code was not retained, so the cause is unknown. Hyprland was back to the original Ghostty-only client list. The initial cursor `(493,491)` was restored exactly. Monitor, client, workspace, active workspace/window, and config-error snapshots compare byte-for-byte against baseline. No temporary virtual wheel device remains; the fixture hash is unchanged. See [`restoration-checks.txt`](restoration-checks.txt).
