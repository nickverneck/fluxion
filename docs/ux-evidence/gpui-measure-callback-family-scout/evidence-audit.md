# GPUI measured-layout callback-family prototype: evidence audit

Date: 2026-12-07  
Audited worktree: `/tmp/electrocad-gpui-callback-family-scout`  
Base commit: `a5195b064940c619c5d8aeed57c2b45a0c6fa29a`

## Findings

**No evidence-integrity blocker found for this temporary prototype.** The source and patch were not modified during the audit.

- All three files listed in `SHA256SUMS` verify: `report.md`, `combined-temporary-source.patch`, and `callback-family-source.patch`.
- The combined patch contains exactly eight paths: five pinned GPUI authoring files (`window.rs`, `profiler.rs`, `elements/text.rs`, `elements/list.rs`, `elements/uniform_list.rs`) and three Workbench files (`Cargo.toml`, `Cargo.lock`, `src/main.rs`).
- The clean verifier is at base `a5195b064940c619c5d8aeed57c2b45a0c6fa29a`. I byte-compared all eight resulting files against the scout worktree; each `cmp -s` returned success. The verifier's Workbench diff contains the expected three app files. This independently confirms the reported patch output, though the original `patch --dry-run` command stdout was not retained in the evidence folder.
- The evidence folder does not contain a `validation.log` or a file with captured validation stdout. I therefore reran the validation commands in the scout worktree using its existing isolated target at `/tmp/electrocad-gpui-callback-family-target`:
  - Profiler-feature `cargo test`: **353 passed, 0 failed, 0 ignored**.
  - Profiler-feature `cargo check`: passed.
  - Profiler-feature `cargo check --tests`: passed.
  - Workbench `cargo fmt --all -- --check`: passed.
  - `rustfmt --edition 2024 --check` on the five patched GPUI files: passed. Edition 2024 is required by the pinned source's existing let-chain syntax.
  - `git diff --check`: passed.
- Cargo emitted the existing pinned GPUI unused `scheduler::RunnableMeta` warning during the checks/tests. The report correctly does not present a native UI capture or measured family performance claim.

## Scope and limitations confirmed

The report correctly distinguishes callsite-family counts from work that bypasses measured callbacks: inferred `List` and `UniformList` use the measured-layout path, while their `Auto` branches do not; `Text` categorizes the callsite family even when its callback can use a cached layout. Public/custom calls go to `Other`.

The report also correctly states that nested invocation counts are attributed to each invoked family while elapsed union time is assigned to the outermost callback family. These are inclusive family buckets, not exclusive callback self-times. No native capture was made, so the relative cost of Text, List, UniformList, and Other remains unknown.

The additive diagnostic fields on public profiler-only `DrawPhases` are explicitly identified as a temporary transport/API-surface concern. The prototype is not API-neutral if adopted upstream; this does not affect the ElectroCAD design/project/simulation interfaces in this isolated experiment.

## Conclusion

Patch and checksum integrity pass. The reported 353-test count and principal formatting/check commands were independently reproduced; the original run logs were not retained, so this audit records its own rerun instead of claiming validation-log verification. The eight output files match the clean verifier byte-for-byte. The prototype is suitable for fresh source review and, after the active Wayland critic releases the display, a separate bounded capture. It does not justify an optimization until capture data identifies a contributor.
