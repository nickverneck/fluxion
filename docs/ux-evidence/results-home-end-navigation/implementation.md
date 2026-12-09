# P3 #70 — Results Home/End navigation from focused controls

## Change

Home and End now navigate the Results scroll position when focus is on the Field, Ledger, Tolerance, Up, or Down controls. Home returns to the plot origin; End moves to the cumulative energy ledger. These controls retain their existing sequential Tab order. Their focus handles also keep keyboard and accessibility focus on the activated control while the results scroll.

## Coverage

`results_ledger_and_tolerance_jumps_are_visible_and_preserve_run_and_view_state` now focuses Ledger and Tolerance directly at 1000×700 and 1256×756. For each control, it dispatches Home and End, checks the plot/ledger destination, verifies focus remains on the control, and compares selected sample, result time, ledger, run status, run ID, and camera before and after. The pre-existing Results-tab Home/End and pointer jump coverage remains in place.

## Validation

- Focused TestPlatform test: passed (1/1).
- Full Workbench TestPlatform suite: passed (459/459).
- Strict all-target Clippy: passed.
- Release build: passed.
- Formatting and `git diff --check`: passed.
- Fresh native Wayland retest: pending.

## Frozen build

- Source: `prototypes/workbench-ui/src/main.rs`
- Source SHA-256: `db4caca9ed1bd3a8387a13295bb77467fe6bb6ff5b0d9738c1618dd79171f1f8`
- Release binary: `prototypes/workbench-ui/target/release/electrocad-workbench-prototype`
- Release binary SHA-256: `0026adc79a38e7983a198c9df8b014cbb5e00f6459c41d303278282530cacbff`
