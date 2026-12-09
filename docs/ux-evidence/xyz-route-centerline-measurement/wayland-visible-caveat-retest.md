# Native Wayland retest: visible XYZ-to-route caveat

**Decision: Pass.** The complete XYZ-to-route result card and its visible rounding caveat fit inside Properties without clipping or overlap at 1000×700 and 1256×756, in both Viewport and Results. The Same route mode retains its pinned saved-point summary and actions.

Reviewed 2026-12-09 in Hyprland on native Wayland (`WAYLAND_DISPLAY=wayland-1`, `xwayland=false`). The app used the HDMI-A-1 monitor at scale 1. The V5 fixture was opened by typing its absolute path into the project-path field and pressing Return; the file picker was not used.

## Revision and build

| Artifact | SHA-256 |
|---|---|
| `crates/geometry/src/lib.rs` | `3a2224e74d14cd24cec76bba48d22cbf6a4fd3609a4d9857a37ce24327c28c1e` |
| `prototypes/workbench-ui/src/main.rs` | `7465f3527741cf7020cdd05aaa69697851a30002e83ce5cb0f116ae65621cef8` |
| `target/workbench-ui/release/electrocad-workbench-prototype` | `966a4eb8a7de91be1cc4dcf53a5bcea6c2ccb5524eaa0d6f0ee07000ef8c2101` |

Built successfully with `rustc 1.97.1 (8bab26f4f 2026-07-14)` and `cargo 1.97.1 (c980f4866 2026-06-30)` using:

```sh
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target/workbench-ui \
TMPDIR=/home/nick/dev/fluxion/target/workbench-ui/tmp \
cargo +1.97.1 build --release --manifest-path prototypes/workbench-ui/Cargo.toml
```

## Result and layout

The selected Outbound fixture route is `(0,0,0) → (0,0,2) → (1,0,2)` m. I entered query `(0.4,0.3,2.5)` m with Wayland compositor keyboard input and activated Measure. The result was `0.58309518948452999 m`, nearest point `(0.4,0,2) m`, zero-based segment index `1`, fraction `0.4`, and station `2.4 m`.

The visible card includes distance, nearest XYZ, zero-based segment index, fraction, station, and the caveat equivalent to: “Distance uses the ideal saved centerline; nearest XYZ is rounded to f64. No surface clearance, contact, or connectivity.” In the screenshots the card and controls do not overlap. AT-SPI bounds show the card entirely within the Properties region and below the mode, coordinate, and Measure controls:

| Window and view | Result card bounds (app-local) | Screenshot crop SHA-256 |
|---|---:|---|
| 1256×756 Viewport | `[977,253,256,114]` | `a9d55bfac914dbe9442e9b3045d7c55613a6b053eb58de227ecfc746df48bf4e` |
| 1256×756 Results | `[977,253,256,114]` | `5e9aedceb78016b1f8aedf9bf3a50c97e50539898af73461b7d225efe6b121d3` |
| 1000×700 Viewport | `[797,272,184,130]` | `b297155caaa0d8f6b2abfbd4bfecea40fd819d75e35da0c56e1b61832f3a778e` |
| 1000×700 Results | `[797,272,184,130]` | `aa064e941247eed184cdcba5b45113829386e5d38ac13d8384868af47633068d` |

Screenshots: [1256 Viewport](wayland-visible-caveat-retest/measure-1256-viewport.png), [1256 Results](wayland-visible-caveat-retest/measure-1256-results.png), [1000 Viewport](wayland-visible-caveat-retest/measure-1000-viewport.png), and [1000 Results](wayland-visible-caveat-retest/measure-1000-results.png). Adjacent `*-capture.json` files record full-output hashes, window geometry, monitor, and native Wayland status. Adjacent `*-atspi-atspi.json` files record component bounds and the full-precision accessible result description.

In `Same route` mode at 1000×700, the saved summary bounds were `[797,97,184,107]`; Inspect was `[797,208,90,29]`; Point controls was `[891,208,90,29]`; and the mode control was `[906,241,75,21]`. The [capture](wayland-visible-caveat-retest/same-route-pinned.png) shows these controls pinned, with crop SHA-256 `05248105c6d7a1d5ea03ec40d3d12a8c8016bf13ba1077e209bf3e7e16640ba0`.

## Run and project invariance

After measurement I ran the fixture for one simulated hour, reaching sample 3600 at `3600 s`, then remeasured the same XYZ query after the run. The project path and opened-file status, final sample, completion status, and all eight energy-ledger rows were identical before and after remeasurement. This comparison is preserved in [evidence-summary.json](wayland-visible-caveat-retest/evidence-summary.json), alongside the hashes and layout bounds. The run finished without saving the fixture.

AT-SPI initially exposed no Workbench tree while `org.a11y.Status.IsEnabled=false`; I enabled it temporarily to inspect the tree and component bounds. The bridge emitted unknown-signature warnings, but exposed 152 nodes and usable bounds. I closed the review app and restored `org.a11y.Status.IsEnabled=false` and `toolkit-accessibility=false`; `screen-reader-enabled` remained `false`. No screen reader was used.
