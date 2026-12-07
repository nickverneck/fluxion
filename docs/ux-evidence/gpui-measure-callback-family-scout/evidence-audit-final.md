# GPUI measured-layout callback-family prototype: final evidence audit

Date: 2026-12-07  
Audited worktree: `/tmp/electrocad-gpui-callback-family-scout`  
Base commit: `a5195b064940c619c5d8aeed57c2b45a0c6fa29a`

## Result

**Evidence integrity passes for the final temporary prototype.** I did not modify the source or either patch. I verified the existing checksum entries, independently reproduced patch application and all eight output-file comparisons, and checked the final source review against the report and retained logs.

## Checks

- The pre-audit `SHA256SUMS` entries all verified. This manifest did not yet cover `source-review-final.md`; this audit and the final source review are now added to it and verified below.
- I assembled a fresh scratch tree from pristine `bite-gp-authoring` 1.25.203 registry source and the Workbench files at base `a5195b0`. `patch --dry-run -p1` and patch application both passed. Strict byte comparisons matched all eight changed files: five GPUI authoring files and three Workbench files.
- `validation-profiler-tests.log` records 354 tests run and **354 passed, 0 failed, 0 ignored**. It includes the exact-closure summary, deliberate mismatch, and bounded 60-sample tests. The source contains those corresponding assertions. The report's test count matches the retained log.
- `validation-default-check.log`, `validation-profiler-check.log`, and `validation-profiler-check-tests.log` record successful checks. The sole warning is the pinned GPUI `scheduler::RunnableMeta` unused import, which the report correctly identifies as pre-existing. `validation-format.log` records successful Cargo formatting, GPUI `rustfmt`, and `git diff --check` runs.
- The direct GPUI dependency unit-test attempt did **not** run: `validation-accounting-unit-test.log` ends with 241 compile errors, including missing upstream image/font assets and missing `TestDispatcher` APIs. The nested mixed-family helper test is present in the patch and source-reviewed, but remains unexecuted. The report and `source-review-final.md` state this limitation accurately.
- No native capture is claimed. The report says the app was not launched and the artifact folder contains no capture files; therefore there is no empirical family-performance result to infer from this prototype.

## Source-review assessment

`source-review-final.md` is present and does not overclaim. Its approval is scoped to an isolated temporary diagnostic experiment, it identifies the public profiler-only `DrawPhases` compatibility caveat as an adoption blocker unless addressed, and it requires a later native capture before any performance attribution conclusion. Its account of nested time, closure residuals, the 60-sample bound, and the unexecuted GPUI helper test agrees with the code and retained logs.

The earlier `evidence-audit.md` is historical and audits the prior 353-test prototype revision. The final report and retained final validation log record the later 354-test revision; this audit supersedes that older audit for the current files.

## Conclusion

The final report's verification claims match the available evidence, and the combined patch reproduces byte-for-byte from the stated base and pristine dependency source. The GPUI helper's direct unit test remains an explicit validation limitation. This audit makes no native UI, performance, or product-readiness claim.
