# Independent source review — P2 #65 measured probe overlay layouts

**Verdict: source approved; no blocking issue found.** Reviewed `prototypes/workbench-ui/src/main.rs` SHA-256 `b5adbfe6bdf12571574ccb200b1c73b441fb944b88c9c696a19810118ff3e7db` (git blob `135b78cb153d7b07855c55353379fb72d0be013e`).

The supported-size UI cases now read the painted `viewport-canvas-input` bounds only after Results is hidden and the viewport layout is settled. The measured origin and extent are installed for camera projection, overlay placement, and picking. The former fixed 620×500 canvas remains only in two pure geometry tests explicitly documented as synthetic stress layouts. A stale Results-view size is no longer used for the viewport assertions.

The V5 fixture hash `a5abcce1dbaae28b610edb0b644cc61cb40a94875decde35bac35ecc09512bfc` has BatteryPositive and BatteryNegative anchors at opposite corners. The deterministic +Z / 5 logical px pan fixture produces:

| Window | Canvas size | BatteryPositive center | Initial candidate | Relocated origin |
| --- | ---: | ---: | ---: | ---: |
| 1000×700 | 600×343 | (202.6, 87.7) | (16, 90) | (256, 90) |
| 1256×756 | 710×395 | (242.8, 101.0) | (16, 90) | (288, 90) |

The single BatteryPositive diamond outline intersects the original 260×40 candidate in both cases: at compact size the measured center is 2.3 px above the card and the 9.45 px outline radius reaches into it; at wide size the center is inside the card. The production layout uses a larger conservative stacked-marker extent plus its configured clearance when choosing the relocated slot. The regression asserts the marker-free default origin, outline-envelope/card intersection, exact relocation, rendered chip position, and view-only invariant. Marker picking converts local projected coordinates through `window_point_from_local`, preserving the non-zero canvas origin. Existing dense-layout fallback/Results explanation assertions pass on the measured canvases.

Independent validation: `magnetic_probe_panel_layout_tests` passed **10/10**, the broader `magnetic_probe` filter passed **32/32**, `cargo +1.97.1 fmt --all -- --check` passed, and `git diff --check` passed. The implementation report records strict all-target Clippy and release-build success.

This review approves the source and TestPlatform coverage only. Native Hyprland evidence must still verify the actual marker/chip overlap and relocation, marker selection/focus, blank-chip click-through, and Results/energy-ledger/sample invariance using the [fixture recipe](p2-65-native-overlap-fixture.md). The TestPlatform outline check is a projection/envelope assertion, not a substitute for native visual evidence.
