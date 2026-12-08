# Results disclosure focus-reveal Wayland retest

## Outcome

The requested source was built and launched on native Hyprland Wayland. The one-hour demonstration completed in about three seconds with 3,600 retained reports. Outbound Cu AWG12 and Return Cu AWG14 produced separate temperature and current-density series; the endpoint lumped current-density magnitudes were 601,756.36 A/m² and 956,830.09 A/m². The chart labels the result as a cross-section average and distinguishes it from the local infinite-cylinder preview.

At both 1000×700 and 1256×756, real Tab traversal reached the four chart-detail disclosures and exact-sample disclosure. Space opened the current-density details and kept its toggle focused. Tab moved to exact-sample values, Shift+Tab returned to the still-open density toggle, and AT-SPI Click also opened the details while focusing the toggle. The accessible toggle name changing from “Show exact data details…” to “Hide exact data details…” is the expected expanded state.

Focused disclosure and sample buttons retained at least 6 px between their painted bounds and the Results viewport edge, above the fixed fidelity banner. In compact mode, density and exact-sample focused bounds were `[185,444,584,31]`; the Results viewport was `[176,121,602,360]` (exclusive bottom y=481), and the fidelity banner began at y=487. In wide mode, the density and exact-sample bounds were `[253,496,694,31]`; the Results viewport was `[244,121,712,412]` (bottom y=533), and the banner began at y=543. See [compact density focus](tab-9-1000x700.png), [compact exact-sample focus](tab-10-1000x700.png), [wide density focus](tab-9-1256x756.png), and [wide exact-sample focus](exact-sample-focused-1256x756.png).

## Follow-up found: chart-group focus clipping

The three P2 #58 disclosure controls pass. Their parent chart groups are separate Tab stops and expose a remaining compact-mode clipping issue, now recorded as P2 #59 in the backlog. At 1000×700, the focused current-density chart group reports bounds `[176,197,602,312]`, extending 28 px below the Results viewport's y=481 bottom; its focus outline is visibly clipped in [the focused chart capture](tab-5-1000x700.png). The other three chart cards have 289 px bounds from y=197 to y=486, five pixels past that viewport. At 1256×756, the density group ends at y=509 within the viewport bottom y=533. The follow-up should reveal each chart group's recorded bounds with a 4 px focus inset on Tab/Shift+Tab, or make the compact chart sizing fit, while retaining accessible chart focus.

## Sample, project, and energy invariance

The selected sample moved from report 3600 to report 3596 during traversal. The project remained “48 V discharge bench”; run #1 remained Complete with all 3,600 reports. All eight cumulative ledger entries, including the numerical residual, matched exactly before and after sample navigation. See [ledger comparison](ledger-invariance.json), [baseline tree](hour-run-tree-1256x756.json), and [post-navigation tree](after-sample-navigation-tree-1000x700.json). The AWG14 edit was in-memory only; the app was closed without saving.

## Build and environment

- Hyprland 0.57.2, Wayland `wayland-1`, HDMI-A-1 3840×2160 at scale 1; app client reported `xwayland=false`.
- Build command: `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui cargo +1.97.1 build --manifest-path prototypes/workbench-ui/Cargo.toml`.
- Source SHA-256: `ebe8d70dd133de9e6e9a40b84b3cfcb4db9d8347140cf6dfba30605b76adf61b`.
- PID 857196 ran `/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype`; `/proc/857196/exe` SHA-256 was `a24b90a3f31c3155ea07bc76ea59d9fdcd81ec8346909492c17339ccfa4e20e8`.

Input used compositor-injected Tab/Shift+Tab/Space and AT-SPI actions; physical keyboard input and spoken screen-reader output were not tested. The test process was closed without saving. Workspace 4, cursor `(3839,1080)`, monitor state, original Ghostty/Chrome clients, toolkit accessibility, AT-SPI enabled state, and screen-reader setting were restored; see [restoration check](restoration-check.json). Evidence file hashes are in [SHA256SUMS](SHA256SUMS).
