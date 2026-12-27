# ElectroCAD

ElectroCAD is a Rust-first, headless-capable engineering simulation project. The first vertical slice is a reduced-order battery, two-wire, resistive-load, and lumped-thermal model. It is not a general SPICE solver, field solver, electrochemical battery model, or distributed thermal solver.

Run the [headless experiments](docs/experiments.md) and inspect the [capability audit](docs/physics-audit.md) and [experiment roadmap](docs/roadmap.md).

Run `bash experiments/run.sh` for headless CSV histories of the discharge,
wire and battery heating, magnetic probes, switched networks, coupled loops,
transformer, motor, generator chain and 2D scalar fields. Optional independent
comparisons are described in the [validation report](docs/experiments.md).

The model uses a flat or SOC-linear battery open-circuit voltage, series internal resistance, copper/aluminum AWG conductors, a resistive load, linear temperature-dependent wire resistance, and fixed-ambient convection. Project V6 can optionally enable one discharge-only Thevenin polarization `Rp || Cp` branch with an exact frozen-resistance exponential step and explicit capacitor energy accounting. This does not add charging or electrochemical cell behavior. Built-in Copper IACS and Aluminum 1350 profiles expose sources, ranges, and caveats; the Aluminum temperature coefficient remains a provisional cross-source inference. The reduced-order model is not an engineering-grade prediction; see [physics scope](docs/physics.md), [material data research](docs/material-data-research.md), and [numerical methods and validation notes](docs/numerical-methods.md).

The separate headless `electrocad-circuit` crate includes DC MNA and fixed and adaptive backward-Euler RLC analysis with scheduled resistive switches and reciprocal inductor pairs. `LinearRlcCircuit` is linear-only; `ShockleyRlcCircuit` adds a bounded fixed-temperature ideal Shockley path with explicit initial-voltage constraints and diode-conduction energy accounting. It is not a general nonlinear transient or SPICE solver; see the [circuit numerical-methods section](docs/numerical-methods.md#fixed-temperature-shockley-backward-euler-transient-slice) for equations, validation references, and limits.

## Run the headless example

Rust 1.97.1 is pinned in `rust-toolchain.toml` for the currently evaluated renderer dependency set. Run the default one-hour example and write structured CSV output:

```sh
cargo run -p electrocad-simulation -- --output simulation.csv
```

The CLI accepts parameters for battery voltage/capacity/internal resistance/cutoff, load resistance, wire material/AWG/length, ambient temperature, convection, step size, duration, and output path. Use `--help` to list all options. Pass `--output -` to write CSV to stdout.

## Validate the workspace

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

The headless `electrocad-project` crate reads strict V1–V7 JSON and writes
V7 for affine OCV or V6 for flat OCV, including optional SI conductor routes,
project-local IDs, terminal metadata, and the optional battery polarization
branch. V1–V5 migrate with polarization disabled. It validates loaded
configurations through the simulation model. The isolated workbench prototype
provides native Open and Save As pickers through the pinned GPUI prompt APIs,
alongside editable typed paths as a fallback. The Project panel visibly offers
Save As. Native Hyprland Wayland review confirmed GTK portal Open/Save selection,
cancellation, focus return, and Save chooser defaults; X11, overwrite prompts,
portal failure, and Orca remain unverified. Linux uses the XDG Desktop Portal;
Open filters and an initial Open directory are not configurable in the pinned
API. See the [live portal critic report](docs/ux-evidence/native-project-file-dialogs-wayland-2026-12-03/critic-report.md), [project format](docs/project-format.md), and [file picker notes](docs/project-file-dialogs.md).

See [architecture](docs/architecture.md), [dependency evaluation](docs/dependencies.md), the [viewport feasibility decision](docs/decisions/ui-3d-feasibility.md), the [viewport feasibility UX review](docs/ux-review.md), the [workbench UX review](docs/ux-review-workbench.md), the [direct-wgpu UX review](docs/ux-review-wgpu.md), [V2 route viewport UX review](docs/ux-review-workbench-v2-route-viewport.md), [roadmap](docs/roadmap.md), and [backlog](docs/backlog.md) for current decisions and next work.

An isolated [desktop workbench prototype](prototypes/workbench-ui/README.md) uses the headless model and a same-device GPUI/wgpu viewport. V1 retains its fixed illustrative layout. V2 renders only the saved conductor route centerlines in a normalized local display frame; component poses and terminal locations are not modeled, and diameter-scaled conductor solids are not rendered. The selected-wire inspector derives the nominal bare-conductor diameter from AWG and states that insulation is excluded; see the [implementation note](docs/ux-evidence/route-bare-conductor-diameter/implementation.md). It remains a prototype rather than a complete CAD workflow. The [round 25 wire-inspector focus review](docs/ux-review-workbench-round25-wire-focus.md) and [independent Return UX critique](docs/ux-review-workbench-round25-return-critic.md) verify Tab/Shift+Tab visibility for every wire property on both conductors at 1000×700 and 1256×756. [P1 #32](docs/ux-review-workbench-round26-hierarchy.md) fixes wide-short hierarchy focus and row visibility; the [round 27 discoverability implementation](docs/ux-review-workbench-round27-hierarchy-overflow.md) and [independent UX critique](docs/ux-review-workbench-round27-hierarchy-critic.md) verify the pinned hierarchy guidance and Battery pointer shortcut at 1000×700 and 1256×756, with a 1256×1000 regression. Physical wheel validation remains open as P2 #15. The [round-28 focus-order follow-up](docs/ux-review-workbench-round28-hierarchy-accessibility.md) corrects GPUI negative-index tab-stop semantics; screen-reader validation remains open under P1 #11. The [final tab-transition UX check](docs/ux-review-workbench-round26-tab-transition-critic.md) verifies the sidebar-to-tree focus order.
