# Shockley transient clone/build profile

**Date:** 2026-12-07  
**Revision:** `1e4d10d` plus the uncommitted benchmark example  
**Build:** Cargo release profile, x86_64, Rust 1.97.1 / LLVM 22.1.6  
**Host:** AMD Ryzen 7 2700X (8 cores / 16 threads), Arch Linux, Linux 7.3.7-zen1-1-zen  

## Method

The repeatable harness is [`shockley_transient_profile.rs`](../../../crates/circuit/examples/shockley_transient_profile.rs). It builds one shared 1 V source and 1, 8, or 32 identical parallel branches. Each branch has a 1 kΩ resistor, a 1 µF capacitor initialized at 0 V, and an ideal fixed-temperature Shockley diode (`Is=1e-12 A`, `n=1`, 300 K). The transient step is 100 µs.

Run the release profile and save structured samples with:

```sh
cargo run --quiet --release -p electrocad-circuit --example shockley_transient_profile > docs/benchmarks/shockley-transient-clone/results.jsonl
```

The harness warms clone-only batches with 2,000 operations, companion-build batches with 50 operations, and full-run batches with two runs. It then records nine measured batches for each metric. The median is the middle sorted batch mean; p10/p90 choose the sample at index `round((n−1)·p)` from the sorted nine observations. It measures:

- **clone only:** cloning and dropping the static `Circuit` containing sources, resistors, and diodes;
- **clone plus capacitor companions:** cloning that circuit, then adding one BE resistor and history-current source per capacitor, with `R=dt/C` and `I_history=−(C/dt)·0.5 V`;
- **full transient:** the real `ShockleyRlcCircuit::run_backward_euler` call for 200 steps, including validation, per-step network construction, Newton/MNA solves, sample allocation, and energy reporting.

The first two measurements isolate the data-structure operations; they are not profiler attribution from inside the solver. The companion case uses the same element kinds, branch terminals, SI values, and builder validation, with synthetic collision-free IDs. Full-run time is divided by 200 for the per-step comparison. No CPU affinity or frequency pinning was used.

## Results

Times are release-profile wall-clock nanoseconds. Ranges are p10–p90 across nine batches.

| Parallel branches | Circuit clone | Clone + capacitor companions | Full transient step | Clone / full step | Clone+companions / full step |
|---:|---:|---:|---:|---:|---:|
| 1 | 267 ns (265–277) | 773 ns (767–791) | 34.4 µs (33.7–34.9) | 0.78% | 2.25% |
| 8 | 2.44 µs (2.42–2.47) | 8.93 µs (8.93–8.98) | 166 µs (165–167) | 1.46% | 5.37% |
| 32 | 9.40 µs (9.39–9.43) | 41.1 µs (41.1–41.2) | 674 µs (670–678) | 1.39% | 6.10% |

The nine raw batches and harness metadata are in [`results.jsonl`](results.jsonl). The benchmark source SHA-256 is `e20fd0c4ef51f014b77f209b1a7bc85f96174175154f196806c335d887337cff`; raw result SHA-256 is `7dedee0c5c22087cccefccf21d7caa0afe120d46f99e3fcff33a9987feb907ab`.

## Interpretation and limits

Bare cloning accounts for at most 1.5% of a measured step for these networks. Cloning plus capacitor companion construction accounts for at most 6.1%. This measurement does not justify changing the current implementation for the tested sizes; no production solver changes were made. Companion assembly costs more than bare cloning, while Newton/MNA solve and result/energy work dominate the full step.

This is a small, synthetic star network on one host, not a general performance claim. The full-step metric also includes sample allocation and the rest of the solver. The isolated build metric does not include solver execution and is not a flamegraph. Larger networks, inductors, other topologies, or different hardware may have different proportions; profile those workloads before scaling or optimizing.
