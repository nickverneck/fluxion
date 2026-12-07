# GPUI measured-layout callback-family scout

Date: 2026-12-07  
Base: ElectroCAD `a5195b064940c619c5d8aeed57c2b45a0c6fa29a`  
Scope: source inventory and a temporary, bounded diagnostic prototype. No native UI capture or performance claim was made.

## Result

In pinned Bite GPUI 1.25.203 authoring source, the internal measured-layout callsites map cleanly to `Text`, `List`, and `UniformList`. The public custom-element entry point can default to `Other`, so callers outside these internal elements remain visible rather than being silently folded into a known family. The family tag and internal dispatch hook are crate-private and the public `Window::request_measured_layout` function signature is unchanged.

The prototype builds and its workbench test suite passes. Follow-up fixes below remove the new default-build warnings, add per-sample family-duration closure reporting, and add direct nested-family accounting coverage in the temporary GPUI source. The source patch is generated directly against pristine pinned source and the `a5195b0` app. The latest clean-apply reproduction is documented below.

One API boundary needs review before any adoption: the app reads diagnostics through GPUI's public profiler `DrawPhases` structure, so this prototype adds public diagnostic payload fields there. This is confined to an isolated source copy, opt-in profiler diagnostics, and a temporary app Cargo path patch; it does not alter ElectroCAD's design/project/simulation interfaces. It is therefore suitable as a temporary experiment, but it is not a claim that the reporting transport is API-neutral if later upstreamed.

## Source inventory

The dependency is registry `bite-gp-authoring` version `1.25.203`, Apache-2.0. Its normalized Cargo metadata records Bite source commit `ac14881fe55e95c7aa3d581a3a7493b4184a76d7`, upstream GPUI `1.25.2`, amendment 3. The checked source copy is under `target/gpui-prepaint-temp/bite-gp-authoring-1.25.203` in the scout worktree.

| Family | Pinned source location | Scope and notes |
|---|---|---|
| Text | `bite-gp-authoring/src/elements/text.rs:634` | `TextLayout::layout` creates a measured callback for shaping, wrapping, truncation, and layout-size selection. The callback can use a cached text layout under its explicit cache conditions; the tag classifies the callsite family, not guaranteed uncached shaping work. |
| UniformList | `bite-gp-authoring/src/elements/uniform_list.rs:290` | Only the `ListSizingBehavior::Infer` branch calls measured layout. The `Auto` branch uses `request_layout` and does not appear in measured-callback totals. |
| List | `bite-gp-authoring/src/elements/list.rs:1491` | Only the `ListSizingBehavior::Infer` branch calls measured layout. The `Auto` branch uses `request_layout` and is absent from these totals. |
| Other | `bite-gp-authoring/src/window.rs:6049-6055` | Public custom-element `Window::request_measured_layout` delegates internally to the family-aware function with `Other`. This catches external/custom calls and future internal callers that have not been explicitly labeled. |

A full `rg` of the pinned authoring source found the three element callsites plus the public method and the lower-level layout-session dispatch. There are no additional internal element callsites to classify. Labels are assigned at those callsites; categories are not inferred from element names or runtime heuristics.

## Instrumentation semantics and limits

- Fixed family order is `Text`, `List`, `UniformList`, `Other`.
- Invocation counters increment for each measured callback invocation, including nested calls, and use saturating `u64` increments.
- Timing is the union interval for all root measured callbacks. If callbacks nest, the elapsed interval is assigned to the outermost callback's family. Nested time is counted once, and nested invocations are counted under their own family. As a result, an inner family can have nonzero invocation counts and zero family duration when enclosed by a different outer family.
- The four family durations partition the measured-callback union by outermost family, subject to timer resolution and the existing callback accounting path. They are not exclusive self-time estimates and include callback body plus GPUI context-wrapper time.
- Family state is a fixed four-entry duration array and four-entry count array in `WindowFrameState`; no per-callback collection allocation is added. The prepaint diagnostic is compiled only with GPUI's `profiler` feature, and measured only when `ELECTROCAD_GPUI_PREPAINT_DIAGNOSTICS=1` (or `true`) is set in debug builds. Release builds return disabled.
- The prototype workbench retains at most 60 root prepaint samples; later samples increment a dropped counter. Summary-only aggregation is produced from that bounded sample set. Existing draw diagnostics have their own 240-redraw cap. No per-frame file output is introduced by this patch.
- Callsite tagging itself is always present in the temporary source, while counters/timers are gated by the profiler feature and opt-in root diagnostic. A default build without `profiler` has no family timer/counter path.
- The prototype adds fields to public profiler-only `DrawPhases` to transfer the diagnostic data to the workbench. The family enum and method remain crate-private; the normal `Window` method API and all ElectroCAD product model APIs stay unchanged. If this diagnostic is ever retained, decide explicitly whether the additive profiler payload is acceptable or move the transfer to a private diagnostics channel.

## Follow-up fixes and closure reporting

- The default build now cfg-gates `MeasureCallbackFamily::index` and explicitly consumes the internal family argument when profiler instrumentation is disabled. This removes both warnings introduced by the prototype; default `cargo check` now reports only the pre-existing pinned GPUI `RunnableMeta` warning.
- Each bounded root-prepaint sample calculates `abs(sum(family durations) - callback-union duration)` from the same captured sample. The summary reports the number of valid closure samples, mean and maximum residual in nanoseconds, mismatch count, and checked-sum overflow count. The four-duration sum uses `checked_add`; summary accumulation uses saturating arithmetic, so overflow is surfaced rather than wrapped.
- Workbench tests cover exact closure, a deliberate 10,000 ns mismatch, and the 60-sample bound. The full profiler-feature workbench suite passes 354 tests.
- The GPUI source includes a direct nested mixed-family accounting unit test: a 10 ms Text callback encloses a 4 ms List callback, then an independent 5 ms UniformList callback runs. Expected accounting is 15 ms union duration, with all 10 ms assigned to the outer Text family, zero List duration, 5 ms UniformList duration, one invocation per family, and one nested invocation. This test is present in the source patch but could not be executed in the normalized registry crate: enabling its unit-test target fails in unrelated upstream test-support setup (missing platform test APIs/assets; the compiler reported 241 previous errors). The app test suite does not compile dependency unit tests, so the nested GPUI helper remains source-reviewed but unexecuted.

## Patch and verification

`combined-temporary-source.patch` is the complete direct patch for base `a5195b0` plus the copied pinned GPUI authoring source. It includes the existing opt-in root-prepaint attribution needed by the workbench plus this family classification/reporting and follow-up tests. It changes five GPUI authoring files and three workbench files. `callback-family-source.patch` is the GPUI-only source diff against pristine pinned registry source. Both patches are experiment artifacts and are not committed. The accompanying validation logs and report are separate evidence artifacts listed in `SHA256SUMS`.

Validation completed without launching the app or touching Wayland/X11:

- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml` — passed with only the existing GPUI `RunnableMeta` warning.
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler` — passed with only that same existing warning.
- `cargo check --tests --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler` — passed with only that same existing warning.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features frame-pacing-profiler` — 354 passed, 0 failed, 0 ignored. This includes the closure summary and bounded-sample tests.
- Cargo formatting check, `rustfmt --check` for the five modified GPUI source files, and `git diff --check` — passed.
- A fresh minimal verifier assembled from base `a5195b0` app files and pristine pinned GPUI registry source passed `patch --dry-run -p1`; applying the patch and byte-comparing each of the eight patched source/app files against the prototype produced eight matches. The reproduction command and result are recorded in `validation-clean-apply.log`.
- The attempted direct GPUI crate unit-test command failed before running tests because the normalized registry package lacks required upstream test harness support and embedded assets. Its failure log is retained as `validation-accounting-unit-test.log`; it is a validation limitation, not a passing result.

The only compiler warning in app checks is the existing pinned GPUI `RunnableMeta` warning. No native capture was collected in this follow-up.

## Open questions and next capture plan

The source inventory is unambiguous, but actual contribution to frame cost is unknown until a native capture. Text's cached-layout path and the fact that List/UniformList `Auto` sizing bypasses measured callbacks may make family attribution incomplete as a measure of total text/list work. Timing categories also include GPUI wrapper/context time and nested work attributed to the outer family.

After an independent reviewer accepts the patch and the active UI critic releases the display, run matched UI captures with the diagnostic enabled and disabled at the agreed compact-layout workload and sizes. For each condition, warm up, record four runs, retain the bounded 60 same-sample root-prepaint records, and report family invocation totals and per-family mean/p50/p95/max alongside total prepaint and callback-union values. Record unavailable/dropped samples. Check that the per-sample family-duration sum reconciles to callback-union duration within timer rounding. Compare enabled/disabled frame timing to estimate instrumentation overhead. Do not draw optimization conclusions from attribution alone; use a separate controlled intervention after a family is shown to matter.
