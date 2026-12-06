# Paired CLI output publication

Date: 2026-12-05
Scope: stage and publish the simulation and magnetic-field CSV files as one
rollback-aware CLI operation. The simulation model, exported CSV schemas, and
path-alias rules are unchanged.

## Behavior

For file destinations, the CLI creates a staging directory beside each
destination, writes and flushes every CSV there, and copies an existing
destination's permission bits to its staged replacement where the platform
exposes them. No destination is changed until every output is staged. On Unix,
staging directories and files are created with mode 0700 and 0600; new outputs
remain owner-only (0600), and existing output modes are applied after writing
while the staged file is still behind the restrictive directory. On Windows,
staging objects inherit the destination parent's ACL. Users who need staging
data restricted on Windows must place outputs in a directory whose inherited
ACL permits access only to the intended principals.

Publication moves pre-existing destination files into `previous.csv` backups
inside their staging directories, then renames staged files into place. The
directories are on the destination filesystems, so each individual rename
stays on one filesystem and works with the same absent-destination operation
on Unix and Windows. If a backup or publication rename fails, the CLI removes
newly installed files and restores moved backups. If rollback fails, the error
names the staging directories and leaves them intact for recovery. If output
publication succeeds but backup deletion fails, the CLI reports the leftover
directory and keeps that backup. A later directory-only cleanup failure is
also reported on stderr after both outputs are complete.

This does not make two files atomically visible together and does not survive a
process or machine crash as a single transaction. A crash during publication
can leave a mixed generation or a recovery directory. Existing file ownership,
ACLs, and timestamps are not preserved by replacing the file; the permission
bits are copied where supported. Replacing one path of a hard-linked file does
not update its other hard links; those links continue to reference the old
contents. Replacing a `--output -` stream is not possible: if simulation CSV
uses stdout, the optional field file is published separately before writing
the simulation CSV to stdout.

Concurrent processes targeting the same output path are not coordinated. The
path check and rename sequence can race with another writer: on Unix a file
created during publication may be overwritten, while Windows may reject that
rename. Callers must avoid simultaneous writes to the same destination paths.

## Failure-injection coverage

The private filesystem interface injects staging create, staging write, backup
rename, second-output publish rename, rollback rename, and backup-cleanup
failures. Tests exercise pre-existing and absent output pairs. They assert that
staging failures preserve both old files or leave both new destinations absent;
publish failure restores old files or removes newly created files; failed
rollback retains and identifies a recoverable backup; and failed backup
cleanup reports a directory while preserving the backup. A CLI integration
test covers both existing and missing file destinations and validates that
both exported CSVs are produced.

## Validation

| Command | Result |
|---|---|
| `cargo test -p electrocad-cli --quiet` | Passed: 28 unit and 3 integration tests |
| `cargo test --workspace --quiet` | Passed: all test groups, 191 tests total |
| `cargo clippy -p electrocad-cli --all-targets -- -D warnings` | Passed |
| `cargo fmt --all -- --check` | Passed |
| `git diff --check` | Passed |
| `cargo check -p electrocad-cli --all-targets --target x86_64-pc-windows-gnu` | Passed; cross-compile only, no Windows runtime test |

The failure-injection tests run on Linux against real temporary directories and
an injected filesystem-operation wrapper. A Unix regression inspects directory
and staged-file modes from inside the writer callback while replacing an
existing mode-0600 destination; both staging modes are restrictive before the
first CSV bytes are written. The Windows check confirms the portable Rust API
compiles; it does not validate Windows ACL behavior at runtime. Multi-file
atomic visibility and crash recovery remain outside the guarantee.
