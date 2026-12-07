# Simulation metrics fixed-array implementation

The `simulation-result-metrics` subtree is one of the source-mapped GPUI
contributors documented in the [Text layout attribution report](../gpui-text-layout-contributor-attribution/source-mapping/report.md).
Within `simulation_bar`, the current-sample and no-sample branches each created
a fresh `Vec` of exactly five dashboard metrics on every render. Both
constructors now return a five-element array, which keeps the same metric
order and values while removing that `Vec` allocation. The downstream array
iterator constructs the same five tiles. No labels, accessibility metadata,
or rendered controls changed.

This is a source-level allocation reduction in Workbench tree construction.
The source-mapped `simulation-result-metrics` callback group measures
descendant Text callbacks; the five metrics are materialized earlier, before
those Text callbacks run. The existing callback attribution therefore does
not time this allocation. The native profiler's `Workbench.request_layout`
view-self value includes the surrounding tree construction but is broad
context, not a measurement of this block or evidence of a speedup:

| Native size | GPUI request-layout phase mean (p50 / p95 / max) | Workbench `request_layout` view-self mean | GPUI prepaint phase mean |
|---|---:|---:|---:|
| 1000×700 | 3.909 ms (3.814 / 3.947 / 8.888 ms) | 3.897 ms | 26.535 ms |
| 1256×756 | 4.020 ms (3.937 / 3.974 / 8.913 ms) | 4.008 ms | 26.569 ms |

The values come from the baseline's three-second continuous-redraw run; the
per-run and raw GPUI output is retained in the historical [capture folder](superseded-array-only-captures/before/), which is not a source-before/source-after comparison.
They are CPU wall times from a 30 Hz display workload. They are not compositor
presentation times, GPU execution times, or timing for the metric subtree
alone. The separate source-mapping evidence records the subtree attribution
limits.

Validation after the change:

- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --check` — passed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 405 passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler --bin electrocad-workbench-prototype` — passed.

Existing TestPlatform coverage checks dashboard labels, sample scope, residual
separation, wire-temperature role/value accessibility, and compact/wide
layout. The fixed array changes none of those decisions. Fresh native
source-matched captures and non-mutating hierarchy interactions are recorded
separately in the [Wayland comparison report](report.md). The earlier same-array `before/`/`after/` folders and manually labeled pointer
captures are preserved as superseded evidence under
`superseded-array-only-captures/` and `superseded-manual-pointer-captures/`.
