# Paired CLI output final source review

Review date: 2026-12-05
Scope: independent review of the paired simulation/field CSV transaction after
the restrictive staging permission fix. This report supersedes
`source-review.md` for the current snapshot; that earlier report records the
pre-fix permission disclosure. No production source was changed during this
review.

## Findings

No blocking rollback or staging-permission issue remains for the documented
single-writer file-output behavior.

- On Unix, staging directories are created with mode `0700` and staging files
  with mode `0600` at creation (`crates/cli/src/output_transaction.rs:131–155`).
  The regression inspects both modes inside the writer callback while replacing
  an existing `0600` destination, before writing replacement bytes
  (`output_transaction.rs:696–755`). Existing destination permission bits are
  applied only after the complete CSV is staged, while it remains inside the
  restricted directory. New Unix outputs remain owner-only.
- Staging create/write failures occur before destination changes. Existing
  destinations move into same-filesystem backups only after every requested
  file is fully written; publication errors remove installed files and restore
  backups. If rollback itself fails, the error names the retained recovery
  directories. Backup and directory cleanup failures preserve/report the
  relevant paths (`output_transaction.rs:166–298`, `330–455`). Injected tests
  cover absent and pre-existing pairs across create/write, backup rename,
  second publication rename, rollback rename, and cleanup failures.
- Path validation canonicalizes existing non-dangling symlinks before
  publication, rejects dangling symlinks and non-regular destinations, and
  rejects project/output and output/output aliases (`crates/cli/src/main.rs:340–430`).
  A separate end-to-end CLI check confirmed that a symlink to an unrelated
  regular file remains intact while its canonical target receives the CSV.
- The hard-link compatibility change is now documented: replacing one linked
  path does not update other links, which continue to contain the old data.
  Two requested outputs that alias the same inode remain rejected.
- On Windows, staging objects inherit their destination parent's ACL. The CLI
  documentation states that other principals granted parent access can read
  staged contents and recommends a suitably restricted output directory. This
  limitation is explicit; Windows runtime ACL behavior was not tested. The
  Windows GNU all-target compile passed.
- The pair is rollback-aware, not crash-atomic: process or machine failure can
  leave mixed generations or recovery directories. `--output -` cannot be
  rolled back; the field file is published before simulation CSV is written to
  stdout. These limits are documented.
- Concurrent writers to the same output paths are not locked or serialized and
  are outside the guarantee reviewed here. A destination can change between
  existence inspection, backup, and publication. In particular, Unix rename
  can overwrite a concurrently created path, while Windows may reject that
  rename. The CLI docs should state this limitation explicitly before the task
  is closed.

## Validation run independently

| Command | Result |
|---|---|
| `cargo test -p electrocad-cli --quiet` | Passed: 28 unit + 3 integration tests |
| `cargo test --workspace --quiet` | Passed: 191 tests across workspace crates |
| `cargo clippy -p electrocad-cli --all-targets -- -D warnings` | Passed |
| `cargo fmt --all -- --check` | Passed |
| `git diff --check` | Passed |
| `cargo check -p electrocad-cli --all-targets --target x86_64-pc-windows-gnu` | Passed; compile-only, no Windows runtime verification |

## Review conclusion

The earlier Unix staging disclosure is fixed and covered at write time. The
functional rollback paths and recovery behavior have no identified blocker.
Windows ACL inheritance and concurrent writers remain explicit platform and
coordination limits; the latter should be added to the user-facing CLI docs.
The two-file operation does not promise simultaneous visibility or crash
atomicity.
