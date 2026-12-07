# GPUI Text measured-callback contributor attribution

Date: 2026-12-07  
ElectroCAD base: `058a8ef` (`Record viewport GPU timestamp feasibility`)  
Scope: temporary, debug-only source patch, bounded diagnostics, and matched native Wayland capture completed on 2026-12-07.

## Identity and data boundary

Pinned GPUI `Text::request_layout` supplies the Text element's optional `GlobalElementId`. The patch carries an identity key from `TextLayout::layout` into the measured-layout callback. Key selection occurs synchronously during `Text::request_layout`, while GPUI's `ElementIdStack` still contains the active keyed ancestor path: keyed drawable parents push before requesting children and pop after child layout requests return.

Identity kinds are disjoint:

- `direct_text_id`: use the Text element's own `GlobalElementId` when present.
- `keyed_ancestor_group`: if the Text has no own ID, use the full current keyed `ElementIdStack` path. This is group/subtree attribution for the descendants under that path, not a Text-node result. The path is not trimmed to a guessed nearest name.
- `unlabelled`: use this bucket when neither a Text ID nor a non-empty keyed ancestor path is present.

The path is hashed directly with two seeded FNV-1a `u64` digests; no debug formatting, reverse map, element name, accessibility selector, or text content is produced. The high bit of the primary digest is reserved as a direct-vs-ancestor scope tag, so equal hashes across kinds remain disjoint. Hashes are opaque, non-cryptographic identifiers, not anonymization. Equal paths produce repeatable IDs under this pinned GPUI implementation, but they are not a persistent identifier contract across GPUI versions. If two paths share a primary digest but have different fingerprints, they get separate bounded entries and the detected collision is counted. A pair collision (both digests equal) aggregates, and primary collisions among identities already excluded by the per-frame cap cannot always be discovered; overflow is still counted by identity kind.

## Bounded accounting

Hashing and callback accounting run only in a debug build with the GPUI profiler feature and the `ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS=1` opt-in. The frame's cached opt-in flag gates key construction, so disabled frames do not hash element paths. GPUI retains up to 64 identity pairs per root-prepaint frame. The app retains up to 64 identity pairs across the capture and up to 60 root-prepaint samples. It reports per-identity invocation totals and mean/p50/p95/max of per-frame duration totals, with separate unlabelled, GPUI-cap-overflow, and app-capture-overflow frame-total distributions. App capture-cap overflow classifies per-ID durations that were not retained in the aggregate map; it is not an additional time bucket. Class invocation totals and direct/ancestor overflow counts are separate.

Invocation counts include nested Text callback invocations and are charged to each callback's own selected identity. Timing follows the existing outermost-callback union rule: nested intervals are counted once and the interval is attributed to its outermost callback family and identity. Therefore, a keyed-ancestor row describes the callback time charged to that keyed group under this union convention. Same-root Text-family closure compares all GPUI per-ID contributor durations (including durations classified as app capture overflow), unlabelled duration, and GPUI per-frame overflow duration against the Text family union. App capture overflow is included once through the contributor durations, not added a second time. Mismatch counts and residuals are emitted with root-prepaint context.

In debug builds with the GPUI profiler feature, the fixed payload reserves 64 entries per `TextMeasureAttribution`, with each entry containing two `u64`s, a `Duration`, and a `u64` invocation count (40 bytes per entry, 2,560 bytes before counters/alignment). The payload and its root-prepaint state are compiled out when debug assertions are disabled, including release builds that enable the GPUI profiler feature. In matched debug control and instrumented runs, the fixed storage and the `text_measure_contributor_key` call/opt-in flag branch are shared; the timing comparison isolates incremental enabled hashing and attribution work, not total overhead relative to pristine GPUI. The application capture storage is bounded by the 64 identity and 60 root-sample caps.

The measured callback includes GPUI's wrapper work. `TextLayout` cached-size early returns still execute inside and are timed by the callback. Work skipped by GPUI/Taffy layout caches never invokes it and is excluded. `List` and `UniformList` auto-sizing paths use ordinary layout requests and are outside this measured Text-callback attribution. These results are not exclusive Text self-time, total text rendering cost, GPU duration, or presentation timing.

## Validation

All app commands use `CARGO_TARGET_DIR=/home/nick/dev/fluxion/target` to reuse existing dependency artifacts.

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler,gpui-test-support` — 420 passed, 0 failed. Includes the TestPlatform UI suite and the app-cap closure regression.
- The focused `frame_pacing_diagnostics_tests` filter — 13 passed, 0 failed, including ancestor/direct scope separation, unlabelled callbacks, per-frame timing distribution, GPUI/app overflow closure, and overflow classes.
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml` — passed. The only warning is the existing pinned GPUI `scheduler::RunnableMeta` unused import.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler,gpui-test-support --all-targets -- -D warnings` — passed for app targets. Cargo continues to report the same dependency warning, which is capped at the dependency boundary.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler` — passed.
- `cargo check --release --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler` — passed, confirming the attribution payload/state compile out when debug assertions are disabled. The pinned GPUI dependency reports its existing unused `RunnableMeta` and `rems` imports in this release configuration.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check` and `git diff --check` — passed.
- The combined temporary patch applied to pristine GPUI registry source and ElectroCAD base `058a8ef` with `patch -p1 --fuzz=0`; all eight patched files byte-matched this worktree. See [clean apply validation](clean-apply-validation.txt).
- The 4 s runner's focused Python protocol tests — 13 passed — cover binary hash verification and acceptance/rejection of sample counts, dropped/unavailable samples, attribution closure coverage, and root/Text closure completeness and mismatch counters. It verifies the binary at startup and immediately before each app launch, rejects a changed digest, and records the observed digest in per-run metadata. Instrumented summaries require 59–60 retained samples; unavailable=0; attribution closure count equal to retained samples; root callback-family closure count equal to retained samples with zero closure overflow; and zero Text and root callback-family closure mismatches. Because root diagnostics retain at most 60 samples, dropped must be zero when 59 are retained; when all 60 slots are retained, any post-cap drops are recorded in the summary and per-run metadata.
- `sha256sum -c SHA256SUMS`, the preliminary 3 s evidence manifest, and `binary.sha256` — passed after the final 4 s source/build regeneration.

The Workbench/TestPlatform suite compiles GPUI as a dependency and validates the app-side aggregation and reporting. GPUI's own focused `cargo test --lib` was attempted from a temporary standalone copy of its normalized registry package with `profiler,test-support` enabled. The harness fails before tests run because three `include_bytes!` assets (an example image and two workspace fonts) are outside the registry package archive. Captured output is in [gpui-unit-test-attempt.log](gpui-unit-test-attempt.log). This is a package-harness limitation; it does not indicate a failure in the app/TestPlatform suite. The GPUI-source unit tests are preserved in the temporary source patch for execution in its complete upstream workspace.

## Capture protocol and status

The predeclared capture protocol requires 59–60 retained root-prepaint samples for each instrumented run. The first 3 s protocol attempt at 1256×756 retained 58 samples; an unchanged retry also retained 58. Both are preserved under [preliminary 3 s evidence](preliminary-3s/) and excluded, along with all 3 s 1000×700 runs, from final comparisons. The acceptance minimum was not lowered.

The fresh 4 s runner completed with exit status 0: two excluded warmups and four control plus four instrumented runs at each size. Every Workbench client reported `xwayland=false`; all metadata records the same observed binary SHA-256 and source patch hashes. All eight instrumented runs retained 60 root-prepaint samples. The cap then dropped 23–25 additional samples at 1000×700 and 19–21 at 1256×756; those post-cap counts are preserved in raw summaries and metadata. For all eight, unavailable samples were zero, Text attribution closure count and root callback-family closure count were 60, root closure overflow was zero, and both closure mismatch counts were zero.

The aggregate results are in [capture-summary.md](native-capture-4s/capture-summary.md), with per-run aggregates in [capture-summary.json](native-capture-4s/capture-summary.json), raw logs/client metadata, and [the 4 s capture manifest](native-capture-4s/SHA256SUMS). Across four instrumented runs, median per-run Text callback-family mean was 11.162 ms at 1000×700 and 11.291 ms at 1256×756. The largest keyed-ancestor group had median per-run frame means of 2.004 ms and 1.950 ms, respectively. These are group/subtree attributions, not individual Text-node self-time. Control runs do not enable root callback instrumentation, so no Text-family control timing is reported. Draw timing is context only; it does not establish whole-application cost or a bottleneck.

Before and after snapshots plus the restoration check are under [native-capture-4s](native-capture-4s/). The runner exited after restoring workspace 1. Workspace, active Ghostty window, client set, monitor state, Wayland environment, and Hyprland config hash all matched the pre-capture snapshot.

The original 3 s runs and both rejected 58-sample attempts have their raw logs and client metadata preserved in `preliminary-3s/`. Immediate Hyprland restoration checks after each rejected attempt passed for workspace, active Ghostty client, client set, monitor state, and Hyprland config hash. The accepted 4 s cohort's before/after snapshots and restoration check are recorded in `native-capture-4s/`.

No UI contributor optimization is proposed from this diagnostic.
