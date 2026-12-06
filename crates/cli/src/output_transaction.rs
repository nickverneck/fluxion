//! Stages a set of CSV outputs before publishing any destination.
//!
//! Each destination gets a staging directory inside its own parent, keeping
//! staging and publication renames on the same filesystem. On Unix, the
//! directory and staged file are created with mode 0700 and 0600. On Windows,
//! they inherit the destination parent's ACL; users needing restricted staging
//! must use a parent directory with a suitable ACL. Existing destinations are
//! renamed into the staging directory before staged files are installed. A
//! reported publication failure triggers rollback; if rollback itself fails,
//! staging directories are left in place as recovery data.
//! Two paths cannot be made crash-atomic as one unit, so a process or machine
//! failure during the short publication sequence can leave a mixed pair or a
//! recoverable backup directory.

use std::error::Error;
use std::fmt;
use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TRANSACTION_ID: AtomicU64 = AtomicU64::new(0);

type OutputWriteResult = Result<(), Box<dyn Error>>;
type OutputWriter<'a> = Box<dyn FnOnce(&mut dyn Write) -> OutputWriteResult + 'a>;

pub(super) struct OutputRequest<'a> {
    destination: PathBuf,
    write: OutputWriter<'a>,
}

impl<'a> OutputRequest<'a> {
    pub(super) fn new(
        destination: PathBuf,
        write: impl FnOnce(&mut dyn Write) -> OutputWriteResult + 'a,
    ) -> Self {
        Self {
            destination,
            write: Box::new(write),
        }
    }
}

/// Publishes all requested files or attempts to restore every previous
/// destination. Returned directories are committed outputs whose stale
/// backups or staging data could not be cleaned up; callers should report
/// these paths to the user.
pub(super) fn publish_outputs(
    requests: Vec<OutputRequest<'_>>,
) -> Result<Vec<PathBuf>, OutputPublicationError> {
    publish_outputs_with_fs(requests, &mut RealOutputFs)
}

#[derive(Debug)]
pub(super) struct OutputPublicationError {
    message: String,
}

impl OutputPublicationError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for OutputPublicationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for OutputPublicationError {}

trait OutputFs {
    fn create_dir(&mut self, path: &Path) -> io::Result<()>;
    fn create_new(&mut self, path: &Path) -> io::Result<Box<dyn Write>>;
    fn permissions(&mut self, path: &Path) -> io::Result<Option<Permissions>>;
    fn set_permissions(&mut self, path: &Path, permissions: Permissions) -> io::Result<()>;
    fn path_exists(&mut self, path: &Path) -> io::Result<bool>;
    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_file(&mut self, path: &Path) -> io::Result<()>;
    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()>;
}

struct RealOutputFs;

impl OutputFs for RealOutputFs {
    fn create_dir(&mut self, path: &Path) -> io::Result<()> {
        create_staging_dir(path)
    }

    fn create_new(&mut self, path: &Path) -> io::Result<Box<dyn Write>> {
        let file = create_staging_file(path)?;
        Ok(Box::new(file))
    }

    fn permissions(&mut self, path: &Path) -> io::Result<Option<Permissions>> {
        match fs::metadata(path) {
            Ok(metadata) => Ok(Some(metadata.permissions())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn set_permissions(&mut self, path: &Path, permissions: Permissions) -> io::Result<()> {
        fs::set_permissions(path, permissions)
    }

    fn path_exists(&mut self, path: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn remove_file(&mut self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }

    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
        fs::remove_dir_all(path)
    }
}

fn create_staging_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;

        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir(path)
    }
}

fn create_staging_file(path: &Path) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;

        options.mode(0o600);
    }
    options.open(path)
}

struct TransactionEntry {
    destination: PathBuf,
    transaction_dir: PathBuf,
    staged_file: PathBuf,
    backup_file: PathBuf,
    backup_moved: bool,
    installed: bool,
}

fn publish_outputs_with_fs(
    requests: Vec<OutputRequest<'_>>,
    fs: &mut impl OutputFs,
) -> Result<Vec<PathBuf>, OutputPublicationError> {
    if requests.is_empty() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::with_capacity(requests.len());
    for request in requests {
        let transaction_dir = match create_unique_transaction_dir(fs, &request.destination) {
            Ok(path) => path,
            Err(error) => {
                let cleanup = cleanup_transaction_dirs(fs, &entries);
                return Err(failure_with_cleanup(
                    format!(
                        "could not create staging directory beside {}: {error}",
                        request.destination.display()
                    ),
                    cleanup,
                ));
            }
        };
        let staged_file = transaction_dir.join("staged.csv");
        let backup_file = transaction_dir.join("previous.csv");
        entries.push(TransactionEntry {
            destination: request.destination,
            transaction_dir,
            staged_file,
            backup_file,
            backup_moved: false,
            installed: false,
        });
        if let Err(error) = stage_output(
            fs,
            entries.last().expect("entry was just pushed"),
            request.write,
        ) {
            let cleanup = cleanup_transaction_dirs(fs, &entries);
            return Err(failure_with_cleanup(
                format!(
                    "could not stage output for {}: {error}",
                    entries
                        .last()
                        .expect("entry was just pushed")
                        .destination
                        .display()
                ),
                cleanup,
            ));
        }
    }

    for entry in &entries {
        match fs.permissions(&entry.destination) {
            Ok(Some(permissions)) => {
                if let Err(error) = fs.set_permissions(&entry.staged_file, permissions) {
                    let cleanup = cleanup_transaction_dirs(fs, &entries);
                    return Err(failure_with_cleanup(
                        format!(
                            "could not preserve output permissions for {}: {error}",
                            entry.destination.display()
                        ),
                        cleanup,
                    ));
                }
            }
            Ok(None) => {}
            Err(error) => {
                let cleanup = cleanup_transaction_dirs(fs, &entries);
                return Err(failure_with_cleanup(
                    format!(
                        "could not inspect output permissions for {}: {error}",
                        entry.destination.display()
                    ),
                    cleanup,
                ));
            }
        }
    }

    for index in 0..entries.len() {
        let destination = entries[index].destination.clone();
        let exists = match fs.path_exists(&destination) {
            Ok(exists) => exists,
            Err(error) => {
                return Err(rollback_failure(
                    fs,
                    &mut entries,
                    format!(
                        "could not inspect output {}: {error}",
                        destination.display()
                    ),
                ));
            }
        };
        if exists {
            let backup = entries[index].backup_file.clone();
            if let Err(error) = fs.rename(&destination, &backup) {
                return Err(rollback_failure(
                    fs,
                    &mut entries,
                    format!(
                        "could not back up output {}: {error}",
                        destination.display()
                    ),
                ));
            }
            entries[index].backup_moved = true;
        }
    }

    for index in 0..entries.len() {
        let staged_file = entries[index].staged_file.clone();
        let destination = entries[index].destination.clone();
        if let Err(error) = fs.rename(&staged_file, &destination) {
            return Err(rollback_failure(
                fs,
                &mut entries,
                format!(
                    "could not publish output {}: {error}",
                    destination.display()
                ),
            ));
        }
        entries[index].installed = true;
    }

    Ok(cleanup_committed_dirs(fs, &entries)
        .into_iter()
        .map(|(path, _error)| path)
        .collect())
}

fn create_unique_transaction_dir(
    fs: &mut impl OutputFs,
    destination: &Path,
) -> io::Result<PathBuf> {
    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    for _ in 0..100 {
        let id = NEXT_TRANSACTION_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".electrocad-output-transaction-{}-{id}",
            std::process::id()
        ));
        match fs.create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a unique output staging directory",
    ))
}

fn stage_output(
    fs: &mut impl OutputFs,
    entry: &TransactionEntry,
    write: OutputWriter<'_>,
) -> OutputWriteResult {
    let mut writer = fs.create_new(&entry.staged_file)?;
    write(&mut *writer)?;
    writer.flush()?;
    drop(writer);
    Ok(())
}

fn rollback_failure(
    fs: &mut impl OutputFs,
    entries: &mut [TransactionEntry],
    cause: String,
) -> OutputPublicationError {
    let rollback_errors = rollback(fs, entries);
    if !rollback_errors.is_empty() {
        let recovery_dirs = entries
            .iter()
            .map(|entry| entry.transaction_dir.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        return OutputPublicationError::new(format!(
            "{cause}; rollback was incomplete: {}; recovery files remain in: {recovery_dirs}",
            rollback_errors.join("; ")
        ));
    }

    let cleanup = cleanup_transaction_dirs(fs, entries);
    failure_with_cleanup(format!("{cause}; previous outputs were restored"), cleanup)
}

fn rollback(fs: &mut impl OutputFs, entries: &mut [TransactionEntry]) -> Vec<String> {
    let mut errors = Vec::new();
    for entry in entries.iter_mut().rev() {
        if entry.installed {
            if let Err(error) = fs.remove_file(&entry.destination) {
                errors.push(format!(
                    "could not remove newly published {}: {error}",
                    entry.destination.display()
                ));
            } else {
                entry.installed = false;
            }
        }
    }

    for entry in entries.iter_mut().rev() {
        if !entry.backup_moved {
            continue;
        }
        match fs.path_exists(&entry.destination) {
            Ok(false) => match fs.rename(&entry.backup_file, &entry.destination) {
                Ok(()) => entry.backup_moved = false,
                Err(error) => errors.push(format!(
                    "could not restore {} from {}: {error}",
                    entry.destination.display(),
                    entry.backup_file.display()
                )),
            },
            Ok(true) => errors.push(format!(
                "cannot restore {} because a destination file remains",
                entry.destination.display()
            )),
            Err(error) => errors.push(format!(
                "could not inspect {} during rollback: {error}",
                entry.destination.display()
            )),
        }
    }
    errors
}

fn cleanup_transaction_dirs(
    fs: &mut impl OutputFs,
    entries: &[TransactionEntry],
) -> Vec<(PathBuf, io::Error)> {
    let mut errors = Vec::new();
    for entry in entries {
        if let Err(error) = fs.remove_dir_all(&entry.transaction_dir) {
            errors.push((entry.transaction_dir.clone(), error));
        }
    }
    errors
}

fn cleanup_committed_dirs(
    fs: &mut impl OutputFs,
    entries: &[TransactionEntry],
) -> Vec<(PathBuf, io::Error)> {
    let mut errors = Vec::new();
    for entry in entries {
        if entry.backup_moved {
            if let Err(error) = fs.remove_file(&entry.backup_file) {
                // Leave the whole staging directory intact if its previous
                // output cannot be removed, preserving the recovery copy.
                errors.push((entry.transaction_dir.clone(), error));
                continue;
            }
        }
        if let Err(error) = fs.remove_dir_all(&entry.transaction_dir) {
            errors.push((entry.transaction_dir.clone(), error));
        }
    }
    errors
}

fn failure_with_cleanup(
    cause: String,
    cleanup_errors: Vec<(PathBuf, io::Error)>,
) -> OutputPublicationError {
    if cleanup_errors.is_empty() {
        OutputPublicationError::new(cause)
    } else {
        let paths = cleanup_errors
            .into_iter()
            .map(|(path, error)| format!("{} ({error})", path.display()))
            .collect::<Vec<_>>()
            .join(", ");
        OutputPublicationError::new(format!(
            "{cause}; cleanup failed and staging data remains in: {paths}"
        ))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::RealOutputFs;
    use super::{publish_outputs_with_fs, OutputFs, OutputRequest};
    use std::collections::BTreeSet;
    use std::fs::{self, File, Permissions};
    use std::io::{self, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_DIR_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = NEXT_TEST_DIR_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "electrocad-output-transaction-test-{}-{id}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[derive(Default)]
    struct FailurePlan {
        create_file_at: Option<usize>,
        write_at: Option<usize>,
        rename_at: BTreeSet<usize>,
        remove_file_at: Option<usize>,
        cleanup_at: Option<usize>,
    }

    struct InjectedFs {
        plan: FailurePlan,
        create_file_calls: usize,
        rename_calls: usize,
        remove_file_calls: usize,
        cleanup_calls: usize,
    }

    impl InjectedFs {
        fn new(plan: FailurePlan) -> Self {
            Self {
                plan,
                create_file_calls: 0,
                rename_calls: 0,
                remove_file_calls: 0,
                cleanup_calls: 0,
            }
        }
    }

    struct FailFirstWrite(File);

    impl Write for FailFirstWrite {
        fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("injected write failure"))
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    impl OutputFs for InjectedFs {
        fn create_dir(&mut self, path: &Path) -> io::Result<()> {
            super::create_staging_dir(path)
        }

        fn create_new(&mut self, path: &Path) -> io::Result<Box<dyn Write>> {
            self.create_file_calls += 1;
            if self.plan.create_file_at == Some(self.create_file_calls) {
                return Err(io::Error::other("injected create failure"));
            }
            let file = super::create_staging_file(path)?;
            if self.plan.write_at == Some(self.create_file_calls) {
                Ok(Box::new(FailFirstWrite(file)))
            } else {
                Ok(Box::new(file))
            }
        }

        fn permissions(&mut self, path: &Path) -> io::Result<Option<Permissions>> {
            match fs::metadata(path) {
                Ok(metadata) => Ok(Some(metadata.permissions())),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            }
        }

        fn set_permissions(&mut self, path: &Path, permissions: Permissions) -> io::Result<()> {
            fs::set_permissions(path, permissions)
        }

        fn path_exists(&mut self, path: &Path) -> io::Result<bool> {
            match fs::symlink_metadata(path) {
                Ok(_) => Ok(true),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(error) => Err(error),
            }
        }

        fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
            self.rename_calls += 1;
            if self.plan.rename_at.contains(&self.rename_calls) {
                return Err(io::Error::other("injected rename failure"));
            }
            fs::rename(from, to)
        }

        fn remove_file(&mut self, path: &Path) -> io::Result<()> {
            self.remove_file_calls += 1;
            if self.plan.remove_file_at == Some(self.remove_file_calls) {
                return Err(io::Error::other("injected backup cleanup failure"));
            }
            fs::remove_file(path)
        }

        fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
            self.cleanup_calls += 1;
            if self.plan.cleanup_at == Some(self.cleanup_calls) {
                return Err(io::Error::other("injected cleanup failure"));
            }
            fs::remove_dir_all(path)
        }
    }

    fn request(destination: PathBuf, bytes: &'static [u8]) -> OutputRequest<'static> {
        OutputRequest::new(destination, move |writer| {
            writer.write_all(bytes)?;
            Ok(())
        })
    }

    fn paths(directory: &TempDir) -> (PathBuf, PathBuf) {
        (
            directory.path().join("simulation.csv"),
            directory.path().join("field.csv"),
        )
    }

    fn assert_pair(directory: &TempDir, existing: bool, expected: (&[u8], &[u8])) {
        let (simulation, field) = paths(directory);
        for (path, bytes) in [(simulation, expected.0), (field, expected.1)] {
            if existing {
                assert_eq!(fs::read(path).unwrap(), bytes);
            } else {
                assert!(!path.exists(), "{} should not exist", path.display());
            }
        }
    }

    fn assert_no_transaction_dirs(directory: &TempDir) {
        let leftovers = fs::read_dir(directory.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(".electrocad-output-transaction-"))
            .collect::<Vec<_>>();
        assert!(
            leftovers.is_empty(),
            "staging directories remain: {leftovers:?}"
        );
    }

    fn publish_for_test(
        fs: &mut InjectedFs,
        simulation: PathBuf,
        field: PathBuf,
    ) -> Result<Vec<PathBuf>, super::OutputPublicationError> {
        publish_outputs_with_fs(
            vec![
                request(simulation, b"new simulation"),
                request(field, b"new field"),
            ],
            fs,
        )
    }

    #[test]
    fn stages_both_before_replacing_existing_or_creating_destinations() {
        for existing in [false, true] {
            let directory = TempDir::new();
            let (simulation, field) = paths(&directory);
            if existing {
                fs::write(&simulation, b"old simulation").unwrap();
                fs::write(&field, b"old field").unwrap();
            }
            let warnings = publish_for_test(
                &mut InjectedFs::new(FailurePlan::default()),
                simulation.clone(),
                field.clone(),
            )
            .unwrap();
            assert!(warnings.is_empty());
            assert_eq!(fs::read(simulation).unwrap(), b"new simulation");
            assert_eq!(fs::read(field).unwrap(), b"new field");
            assert_no_transaction_dirs(&directory);
        }
    }

    #[cfg(unix)]
    #[test]
    fn replacement_preserves_existing_permission_bits() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TempDir::new();
        let (simulation, field) = paths(&directory);
        fs::write(&simulation, b"old simulation").unwrap();
        fs::write(&field, b"old field").unwrap();
        fs::set_permissions(&simulation, fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(&field, fs::Permissions::from_mode(0o640)).unwrap();

        publish_for_test(
            &mut InjectedFs::new(FailurePlan::default()),
            simulation.clone(),
            field.clone(),
        )
        .unwrap();

        assert_eq!(
            fs::metadata(simulation).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(field).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }

    #[cfg(unix)]
    #[test]
    fn staging_permissions_are_restrictive_while_replacing_a_mode_0600_output() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TempDir::new();
        let destination = directory.path().join("sensitive.csv");
        fs::write(&destination, b"old private content").unwrap();
        fs::set_permissions(&destination, fs::Permissions::from_mode(0o600)).unwrap();
        let destination_for_writer = destination.clone();

        publish_outputs_with_fs(
            vec![OutputRequest::new(destination.clone(), move |writer| {
                let transaction_dirs = fs::read_dir(destination_for_writer.parent().unwrap())
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
                    .filter(|path| {
                        path.file_name()
                            .unwrap()
                            .to_string_lossy()
                            .starts_with(".electrocad-output-transaction-")
                    })
                    .collect::<Vec<_>>();
                assert_eq!(transaction_dirs.len(), 1);
                let transaction_dir = &transaction_dirs[0];
                assert_eq!(
                    fs::metadata(transaction_dir).unwrap().permissions().mode() & 0o777,
                    0o700,
                    "staging directory must be restrictive at creation"
                );
                assert_eq!(
                    fs::metadata(transaction_dir.join("staged.csv"))
                        .unwrap()
                        .permissions()
                        .mode()
                        & 0o777,
                    0o600,
                    "staged file must be restrictive before writing"
                );
                assert_eq!(
                    fs::read(&destination_for_writer).unwrap(),
                    b"old private content"
                );
                writer.write_all(b"replacement private content")?;
                Ok(())
            })],
            &mut RealOutputFs,
        )
        .unwrap();

        assert_eq!(
            fs::read(&destination).unwrap(),
            b"replacement private content"
        );
        assert_eq!(
            fs::metadata(destination).unwrap().permissions().mode() & 0o777,
            0o600,
            "existing output permissions are applied before publication"
        );
    }

    #[cfg(unix)]
    #[test]
    fn new_outputs_keep_owner_only_permissions_after_publication() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TempDir::new();
        let destination = directory.path().join("new.csv");

        publish_outputs_with_fs(
            vec![request(destination.clone(), b"private csv")],
            &mut RealOutputFs,
        )
        .unwrap();

        assert_eq!(fs::read(destination).unwrap(), b"private csv");
        assert_eq!(
            fs::metadata(directory.path().join("new.csv"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }

    #[test]
    fn staging_create_and_write_failures_leave_both_existing_or_absent_outputs_untouched() {
        for existing in [false, true] {
            for plan in [
                FailurePlan {
                    create_file_at: Some(2),
                    ..FailurePlan::default()
                },
                FailurePlan {
                    write_at: Some(2),
                    ..FailurePlan::default()
                },
            ] {
                let directory = TempDir::new();
                let (simulation, field) = paths(&directory);
                if existing {
                    fs::write(&simulation, b"old simulation").unwrap();
                    fs::write(&field, b"old field").unwrap();
                }
                let error =
                    publish_for_test(&mut InjectedFs::new(plan), simulation, field).unwrap_err();
                assert!(error.to_string().contains("stage output"));
                assert_pair(&directory, existing, (b"old simulation", b"old field"));
                assert_no_transaction_dirs(&directory);
            }
        }
    }

    #[test]
    fn second_publish_rename_failure_rolls_back_existing_and_new_destinations() {
        for existing in [false, true] {
            let directory = TempDir::new();
            let (simulation, field) = paths(&directory);
            if existing {
                fs::write(&simulation, b"old simulation").unwrap();
                fs::write(&field, b"old field").unwrap();
            }
            let fail_at = if existing { 4 } else { 2 };
            let mut plan = FailurePlan::default();
            plan.rename_at.insert(fail_at);
            let error =
                publish_for_test(&mut InjectedFs::new(plan), simulation, field).unwrap_err();
            assert!(error.to_string().contains("previous outputs were restored"));
            assert_pair(&directory, existing, (b"old simulation", b"old field"));
            assert_no_transaction_dirs(&directory);
        }
    }

    #[test]
    fn backup_rename_failure_restores_any_destination_already_moved() {
        let directory = TempDir::new();
        let (simulation, field) = paths(&directory);
        fs::write(&simulation, b"old simulation").unwrap();
        fs::write(&field, b"old field").unwrap();
        let mut plan = FailurePlan::default();
        plan.rename_at.insert(2);
        let error = publish_for_test(&mut InjectedFs::new(plan), simulation, field).unwrap_err();
        assert!(error.to_string().contains("previous outputs were restored"));
        assert_pair(&directory, true, (b"old simulation", b"old field"));
        assert_no_transaction_dirs(&directory);
    }

    #[test]
    fn failed_rollback_keeps_the_backup_and_names_recovery_directories() {
        let directory = TempDir::new();
        let (simulation, field) = paths(&directory);
        fs::write(&simulation, b"old simulation").unwrap();
        fs::write(&field, b"old field").unwrap();
        let mut plan = FailurePlan::default();
        plan.rename_at.extend([4, 6]);
        let error = publish_for_test(
            &mut InjectedFs::new(plan),
            simulation.clone(),
            field.clone(),
        )
        .unwrap_err();
        let message = error.to_string();
        assert!(message.contains("rollback was incomplete"));
        assert!(message.contains("recovery files remain in:"));
        assert!(!simulation.exists());
        assert_eq!(fs::read(field).unwrap(), b"old field");
        let backup_contents = fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().unwrap().is_dir())
            .map(|entry| entry.path().join("previous.csv"))
            .filter_map(|backup| fs::read(backup).ok())
            .collect::<Vec<_>>();
        assert!(backup_contents
            .iter()
            .any(|bytes| bytes == b"old simulation"));
    }

    #[test]
    fn backup_cleanup_failure_reports_location_and_preserves_previous_csv() {
        let directory = TempDir::new();
        let (simulation, field) = paths(&directory);
        fs::write(&simulation, b"old simulation").unwrap();
        fs::write(&field, b"old field").unwrap();
        let warnings = publish_for_test(
            &mut InjectedFs::new(FailurePlan {
                remove_file_at: Some(1),
                ..FailurePlan::default()
            }),
            simulation.clone(),
            field.clone(),
        )
        .unwrap();
        assert_eq!(fs::read(simulation).unwrap(), b"new simulation");
        assert_eq!(fs::read(field).unwrap(), b"new field");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].join("previous.csv").exists());
        assert_eq!(
            fs::read(warnings[0].join("previous.csv")).unwrap(),
            b"old simulation"
        );
    }
}
