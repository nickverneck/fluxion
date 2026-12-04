# Route point controls discoverability: native Wayland review

## Setup and method

- Ran a disposable native Wayland Workbench (PID 329841, Hyprland address `0x55a37f5c2d00`, `xwayland=false`) on workspace 4. The protected Workbench PID 259162 was not targeted by any command from this review.
- Opened the copied 70-point fixture at `/tmp/electrocad-route-controls-critic.json`; did not save or edit the project.
- Ran to 3.000 s. The UI reported `Complete · reached t = 3.000 s` and `Sample 3 of 3`; the bottom dashboard showed 4.715 A, 47.623 V, 99.98% SOC, 25.03/25.03 °C, and a 1.047e-13 J residual. These values and Run #1 completion remained visible through the route-control checks.
- Accessibility baseline before interaction was toolkit accessibility on, screen reader off, and AT-SPI off. AT-SPI was enabled temporarily to inspect roles, names, focus, and bounds. Input was synthetic: AT-SPI actions/focus and Hyprland targeted `send_shortcut`; no physical mouse or keyboard input and no speech reader were used.

## Results

At **1256×756**, the saved-route card showed `Show point controls`. AT-SPI exposed one route-specific action named `Show Outbound wire route point controls`, with a description saying it scrolls Properties to the one-based Point number field, names Previous/Next, and leaves the saved route and simulation results unchanged. The action occupied one visible control; no duplicate action appeared in the accessibility tree. Its bounds were `(1107, 189, 126, 29)` in the initial layout.

Activating it scrolled Properties so Measure, Point number, Go, Previous, and Next appeared together, and focused the Point number entry (bounds `(977, 450, 213, 29)`). From P1, activating Next selected P2. Using Go to select P70 showed `Saved · Outbound · P70/70`; Next was disabled. The same completed run stayed at 3.000 s.

At **1000×700**, the action remained visible in the pinned route card. After activating it, the Point number entry was focused and the route navigation row was visible; the P70 Next button was disabled. After returning to P1, activating the reveal action again, and clicking Next, the saved-point status advanced to P2. Run #1 still reported Complete at 3.000 s, with the same dashboard values.

Captures: [1256×756 before](wayland-before-1256x756.png), [1256×756 after reveal](wayland-after-1256x756.png), [1000×700 before](wayland-before-1000x700.png), and [1000×700 after reveal](wayland-after-1000x700.png).

## Limits and follow-up

- The Tab-path spot check focused `Inspect local route around Outbound wire P70` through AT-SPI and sent a synthetic Tab event; AT-SPI still reported Inspect focused. This review therefore does not confirm native Tab traversal or the action's exact sequential Tab position. The automated TestPlatform assertion is documented in the implementation report, but is not native keyboard evidence.
- The action and point navigation were tested with synthetic AT-SPI and Hyprland input, not physical devices or a screen reader.
- At an interior point with a wrapped saved-point context, the navigation row was briefly clipped at the bottom of Properties in one capture; reactivating `Show point controls` brought the full row back into view. This suggests a follow-up check that Previous/Next remain visible after route-point navigation changes the context height.
- Route-point selection changed the highlighted point only. No design save/edit occurred; the viewport framing and completed result remained in place.

This review found the new action discoverable and effective at both requested sizes. The interior-point clipping and unverified native Tab traversal remain explicit follow-ups rather than blanket accessibility claims.

## Workstation cleanup note

During the review, the coordinator observed that the original Workbench PID 259162 and Chrome clients had disappeared from Hyprland/`ps`; no coredump was present. I did not send a kill, close, or terminate command to PID 259162, and I do not know why it exited. The coordinator restored workspace 2 and verified toolkit accessibility on, screen reader off, and AT-SPI off. The original Workbench client was not restored by this review.
