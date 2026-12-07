# Keyed Text source-site mapping

## Result

A three-frame, 1000×700 GPUI TestPlatform run reproduced all ten top opaque hash pairs from the native 1000×700 capture. Every pair mapped to one allowlisted Workbench `main.rs` call site in all three frames. No pair was marked ambiguous or unmapped. All ten retain `keyed_ancestor_group` scope; these durations remain subtree/group measurements, not individual Text self-time.

The raw `Location` lines in the headless output refer to the instrumented Workbench `main.rs`, which includes the temporary source-site diagnostic changes. The four distinct hashes mapped to `tree_row` share one static call site. This identifies the source region; it does not identify a particular runtime row or reveal its content.

| Native capture rank | Opaque hash pair | Instrumented location emitted by this run | Unpatched `89bb9bb` location | Owning source region |
|---:|---|---|---|
| 1 | `ca5923ce79131447_825d91aeea4221c8` | `main.rs:28861:13` | `main.rs:27705:13` | `simulation_bar`, `simulation-result-metrics` group |
| 2 | `ab6fd67932a87196_a073057f98ccd459` | `main.rs:12638:9` | `main.rs:11620:9` | `Workbench::render`, root `electrocad-workbench` region |
| 3 | `9d41e95aee388587_d1f3f87f6ca27412` | `main.rs:22869:13` | `main.rs:21713:13` | `side_panel` region |
| 4 | `e7af7d17d0e56efa_1722a58be0994a97` | `main.rs:14720:17` | `main.rs:13702:17` | `project_text_field` input region |
| 5 | `9f998a4ef833c5e6_d7357da993d42951` | `main.rs:19924:13` | `main.rs:18768:13` | `inspector_panel` label/value region |
| 6 | `a8fbdbc739d9c28c_06c8b7b3f4043ee3` | `main.rs:13657:5` | `main.rs:12639:5` | `tree_row` region |
| 7 | `f4cf009e68605cdf_e1b8a64d53ca9002` | `main.rs:13657:5` | `main.rs:12639:5` | `tree_row` region |
| 8 | `fadbf5137adfe3a8_5c0dfd437311805f` | `main.rs:13657:5` | `main.rs:12639:5` | `tree_row` region |
| 9 | `9da94b5854f22162_b10c6fa0f29fc19d` | `main.rs:13657:5` | `main.rs:12639:5` | `tree_row` region |
| 10 | `b5dfd199bd31ea2d_06e1ad1a175c079a` | `main.rs:28729:13` | `main.rs:27573:13` | `simulation_bar` metric tile region |

The line translation is recorded in [source-line-map.json](source-line-map.json). It aligns the exact `89bb9bb` source file to the instrumented worktree file using Python's standard-library `difflib.SequenceMatcher` with `autojunk=False`. Each listed line belongs to an equal alignment block, and its full line text is identical in both files; the column is therefore preserved. The base and instrumented source SHA-256 digests and line counts are in the artifact so the mapping can be reproduced and checked. The instrumented file has 1,156 more lines than the base file.

The original capture's 1256×756 top-ten set contains the same ten hash pairs. The bounded mapping run used 1000×700 only.

## Data boundary and opt-in behavior

The diagnostic reads Rust's compile-time `Location` only when the debug/profiler diagnostic is enabled by `ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS=1`. It accepts only the Workbench `src/main.rs` spelling or its explicit repository-path suffix. It discards the path immediately and retains a numeric file tag plus line and column. The only source label emitted is `main.rs:<line>:<column>`; no source path string is retained or emitted.

The supplemental mapping does not collect or format ElementIds, Text contents, accessibility labels, project data, or other user content. The preexisting two-seed opaque path hash remains unchanged and is the only dynamic identity emitted. Source-site aggregation keeps at most one candidate site and two status flags per opaque pair. Conflicts are reported as `ambiguous`; a missing/unsupported site is `unmapped`.

Direct Text IDs keep their existing low-bit scope and receive no ancestor source site. The high-bit ancestor-group marker, full-path hash and direct-ID precedence are unchanged. The source-site field is compiled only in debug builds with the GPUI profiler feature. It uses a `Vec`, which adds a fixed 24-byte header to each `ElementIdStack` on 64-bit targets, including when the opt-in is unset. The empty vector performs no heap allocation, and diagnostic `Location` capture, allowlist filtering, and source-site lookup are skipped unless `ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS=1`. With opt-in enabled, the vector is capped at 64 depth-tagged entries, matching the per-frame contributor cap: up to 63 source sites plus one unmapped sentinel when deeper sites exceed the bound. Entries are removed with their matching stack depth, so retained data is bounded by both the active keyed path and the diagnostic cap.

## Capture and build identity

The native capture referenced here is from ElectroCAD base commit `058a8efdda127c1383c7f0ba0989b12f942715a2`, native Wayland, 1000×700; its recorded binary SHA-256 is `022fd2dfafcbd820633d9bfd36c0eeec02ebda606787afc760d4fc48a7fe4013`.

The fresh mapping run is a headless TestPlatform test based on source commit `89bb9bb3528b7b6297f056b088a86df26870c715`, with the original diagnostic patch and this source-map delta applied. Its test executable SHA-256 is `9fc67d866ca8aea5dc03e4ec107756cbfd30760906c36fbf72201deee53668c5`. These are different source/build bases and different binaries. The two source-location columns distinguish coordinates emitted from the instrumented test source from the translated call sites in unpatched `89bb9bb`; equality of all ten opaque pairs links the bounded headless mappings to the capture identities. This is not a native rerun or a measurement comparison.

## Reproduction

From the isolated source-mapping worktree:

```sh
ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS=1 \
CARGO_TARGET_DIR=/home/nick/dev/fluxion/target \
CARGO_BUILD_JOBS=2 \
cargo test --manifest-path prototypes/workbench-ui/Cargo.toml \
  --features 'frame-pacing-profiler gpui-test-support' \
  source_ -- --nocapture
```

This filtered run passed 6 tests, including the allowlist, static-label, conservative ambiguity/missing-site, and bounded Workbench mapping checks. The mapping test itself draws exactly three TestPlatform frames at 1000×700 and asserts that all ten captured `(hash, fingerprint)` pairs are present, are ancestor groups, and have one mapped source site. The public `TextMeasureSourceSite` type and profiler re-export are both gated to debug+profiler builds; default GPUI builds add no such public API symbol.

Other checks passed:

- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml`
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler`
- `cargo check --release --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler`
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler --all-targets -- -D warnings -A unused-imports`
- `rustfmt --check --edition 2024 --config skip_children=true` for edited GPUI source files and `rustfmt --check --edition 2021 --config skip_children=true` for the app
- `patch --dry-run -p1` for both supplemental source-map patches; output is in `patch-apply-validation.txt`

Clippy passes with the existing unused `scheduler::RunnableMeta` import warning in the cached GPUI source suppressed from the strict warning gate. The release check also reports existing unused imports (`scheduler::RunnableMeta` and `rems`) in the cached GPUI source; no new warning from the source-site changes remains.

## Limitations and resolved attempts

No native desktop was used. The source-line mapping is from a short headless run and only identifies static code regions. It does not establish per-row identity or prove that the original native process emitted source metadata. The source-site stack's fixed 24-byte vector header is present per `ElementIdStack` in debug+profiler builds, even when diagnostics are opted out; opted-out execution performs no heap allocation or diagnostic source-site lookup.

The first headless attempt rejected `src/main.rs` because the allowlist initially accepted only the repository-qualified spelling. The crate-relative spelling was added and tested. The initial default-feature workaround made the source-site type unconditional; this follow-up gates it to debug+profiler builds and uses a profiler-private fallback type where needed for other configurations. A direct unit-test attempt on a copied registry GPUI crate was not a valid harness: that generated package copy lacks the GPUI workspace assets and feature unification. The equivalent allowlist test now runs in the Workbench TestPlatform suite.
