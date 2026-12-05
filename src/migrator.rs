use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use time::OffsetDateTime;
use tracing::{debug, error, warn};

use crate::{
    backend::{self, run_migration_result_kind::RunMigrationResultKind},
    database_kind::DatabaseKind,
    error_kind::ErrorKind,
    migration_configuration::MigrationConfiguration,
    run_outcome_kind::RunOutcomeKind,
    script::Script,
};

/// Deletes the configured database if it exists.
///
/// # Errors
///
/// Returns [`ErrorKind::MigrationFailed`] when the database cannot be reached or
/// dropped. It carries the same text that was reported through `tracing`.
pub async fn try_delete_database_if_exists(
    database_kind: DatabaseKind,
    migration_configuration: &MigrationConfiguration,
) -> Result<(), ErrorKind> {
    let result = match database_kind {
        #[cfg(feature = "postgres")]
        DatabaseKind::Postgresql => {
            backend::postgres::try_delete_database_if_exists(migration_configuration).await
        }
        #[cfg(feature = "mssql")]
        DatabaseKind::Mssql => {
            backend::mssql::try_delete_database_if_exists(migration_configuration).await
        }
    };

    match result {
        Ok(()) => {
            debug!("DeleteDatabaseIfExistAsync has executed");
            Ok(())
        }
        Err(error) => {
            const DELETE_DATABASE_FAILED: &str = "DeleteDatabaseIfExistAsync executed with error";
            error!(%error, "{DELETE_DATABASE_FAILED}");
            Err(ErrorKind::MigrationFailed(
                DELETE_DATABASE_FAILED.to_string(),
            ))
        }
    }
}

/// Runs all pending migration scripts found in the configuration's scripts
/// directory, creating the database and tracking table first if needed.
///
/// The run reads `is_cancelled` before it starts and between scripts, and stops
/// when it reads `true`. A cancelled run is not a failure and returns `Ok(())`.
///
/// # Errors
///
/// Returns [`ErrorKind::MigrationFailed`] when the database or the tracking table
/// cannot be created, the scripts cannot be loaded, or a script fails. It carries
/// the same text that was reported through `tracing`.
pub async fn try_apply_migrations(
    database_kind: DatabaseKind,
    migration_configuration: &MigrationConfiguration,
    is_cancelled: &AtomicBool,
) -> Result<(), ErrorKind> {
    const MIGRATION_FAILED: &str = "migration process executed with errors";

    if is_cancelled.load(Ordering::SeqCst) {
        warn!("migration process was canceled from the outside");
        return Ok(());
    }

    debug!(
        database = migration_configuration.database_name.as_str(),
        "start running migrations for database"
    );

    let create_database_result = match database_kind {
        #[cfg(feature = "postgres")]
        DatabaseKind::Postgresql => {
            backend::postgres::try_create_database_if_missing(migration_configuration).await
        }
        #[cfg(feature = "mssql")]
        DatabaseKind::Mssql => {
            backend::mssql::try_create_database_if_missing(migration_configuration).await
        }
    };
    if let Err(error) = create_database_result {
        const SETUP_DATABASE_FAILED: &str = "setup database executed with errors";
        error!(%error, "{SETUP_DATABASE_FAILED}");
        error!("{MIGRATION_FAILED}");
        return Err(ErrorKind::MigrationFailed(
            SETUP_DATABASE_FAILED.to_string(),
        ));
    }
    debug!("setup database executed successfully");

    let tracking_table_result = match database_kind {
        #[cfg(feature = "postgres")]
        DatabaseKind::Postgresql => {
            backend::postgres::try_ensure_tracking_table(migration_configuration).await
        }
        #[cfg(feature = "mssql")]
        DatabaseKind::Mssql => {
            backend::mssql::try_ensure_tracking_table(migration_configuration).await
        }
    };
    if let Err(error) = tracking_table_result {
        const SETUP_TRACKING_TABLE_FAILED: &str = "setup versioning table executed with errors";
        error!(%error, "{SETUP_TRACKING_TABLE_FAILED}");
        error!("{MIGRATION_FAILED}");
        return Err(ErrorKind::MigrationFailed(
            SETUP_TRACKING_TABLE_FAILED.to_string(),
        ));
    }
    debug!("setup versioning table executed successfully");

    let scripts_result = try_list_the_script_filenames(&migration_configuration.scripts_directory)
        .map(|filenames| {
            determine_the_included_filenames(filenames, &migration_configuration.excluded_scripts)
        })
        .and_then(|filenames| {
            try_read_the_scripts(&migration_configuration.scripts_directory, &filenames)
        })
        .and_then(try_determine_the_ordered_scripts);
    let scripts = match scripts_result {
        Ok(scripts) => scripts,
        Err(error) => {
            const SCRIPTS_NOT_LOADED: &str =
                "One or more scripts could not be loaded, is the sequence patterns correct?";
            error!(%error, "{SCRIPTS_NOT_LOADED}");
            error!("{MIGRATION_FAILED}");
            return Err(ErrorKind::MigrationFailed(SCRIPTS_NOT_LOADED.to_string()));
        }
    };

    match run_migration_scripts(
        database_kind,
        migration_configuration,
        &scripts,
        is_cancelled,
    )
    .await
    {
        RunOutcomeKind::Cancelled => Ok(()),
        RunOutcomeKind::Succeeded => {
            debug!("migration process executed successfully");
            Ok(())
        }
        RunOutcomeKind::Failed => {
            error!("{MIGRATION_FAILED}");
            Err(ErrorKind::MigrationFailed(MIGRATION_FAILED.to_string()))
        }
    }
}

/// Runs the scripts in order. After a script fails, the scripts after it are skipped; when the cancel flag is set, the run stops.
async fn run_migration_scripts(
    database_kind: DatabaseKind,
    migration_configuration: &MigrationConfiguration,
    scripts: &[Script],
    is_cancelled: &AtomicBool,
) -> RunOutcomeKind {
    let mut skip_due_to_previous_error = false;

    for script in scripts {
        if skip_due_to_previous_error {
            warn!(
                filename = script.filename.as_str(),
                "script was skipped due to exception in previous script"
            );
            continue;
        }

        let date_time = OffsetDateTime::now_utc();
        let result = match database_kind {
            #[cfg(feature = "postgres")]
            DatabaseKind::Postgresql => {
                backend::postgres::try_run_script(
                    migration_configuration,
                    script,
                    date_time,
                    is_cancelled,
                )
                .await
            }
            #[cfg(feature = "mssql")]
            DatabaseKind::Mssql => {
                backend::mssql::try_run_script(
                    migration_configuration,
                    script,
                    date_time,
                    is_cancelled,
                )
                .await
            }
        };

        match result {
            Ok(RunMigrationResultKind::MigrationWasCancelled) => {
                warn!("migration process was canceled");
                return RunOutcomeKind::Cancelled;
            }
            Ok(RunMigrationResultKind::MigrationScriptExecuted) => {
                debug!(filename = script.filename.as_str(), "script was run");
            }
            Ok(RunMigrationResultKind::ScriptSkippedBecauseAlreadyRun) => {
                debug!(
                    filename = script.filename.as_str(),
                    "script was not run because script was already executed"
                );
            }
            Err(error) => {
                error!(%error, filename = script.filename.as_str(), "script was not completed due to exception");
                skip_due_to_previous_error = true;
            }
        }
    }

    if skip_due_to_previous_error {
        RunOutcomeKind::Failed
    } else {
        RunOutcomeKind::Succeeded
    }
}

/// Lists the filenames of the files in the scripts directory, leaving out subdirectories.
fn try_list_the_script_filenames(path: &Path) -> Result<Vec<String>, ErrorKind> {
    let entries = std::fs::read_dir(path).map_err(|error| ErrorKind::ScriptsDirectory {
        path: path.to_path_buf(),
        source: error,
    })?;

    let mut filenames = Vec::new();
    for entry in entries {
        let entry_path = entry
            .map_err(|error| ErrorKind::ScriptsDirectory {
                path: path.to_path_buf(),
                source: error,
            })?
            .path();
        if !entry_path.is_file() {
            continue;
        }
        let Some(filename) = entry_path.file_name().and_then(std::ffi::OsStr::to_str) else {
            return Err(ErrorKind::InvalidScriptName {
                filename: entry_path.to_string_lossy().into_owned(),
                reason: "the filename is not UTF-8".to_string(),
            });
        };
        filenames.push(filename.to_string());
    }
    Ok(filenames)
}

/// Leaves out the filenames of the excluded scripts.
#[inline]
fn determine_the_included_filenames(
    filenames: Vec<String>,
    excluded_scripts: &[String],
) -> Vec<String> {
    filenames
        .into_iter()
        .filter(|filename| !excluded_scripts.contains(filename))
        .collect()
}

/// Reads each script file, returning its filename with its content.
fn try_read_the_scripts(
    path: &Path,
    filenames: &[String],
) -> Result<Vec<(String, String)>, ErrorKind> {
    let mut script_files = Vec::new();
    for filename in filenames {
        let script_path = path.join(filename);
        let content =
            std::fs::read_to_string(&script_path).map_err(|error| ErrorKind::ScriptsDirectory {
                path: script_path.clone(),
                source: error,
            })?;
        script_files.push((filename.clone(), content));
    }
    Ok(script_files)
}

/// Checks every script and sorts the scripts by date and then by sequence number.
#[inline]
fn try_determine_the_ordered_scripts(
    script_files: Vec<(String, String)>,
) -> Result<Vec<Script>, ErrorKind> {
    let mut scripts = script_files
        .into_iter()
        .map(|(filename, content)| Script::new(filename, content))
        .collect::<Result<Vec<Script>, ErrorKind>>()?;
    scripts.sort_by_key(|script| (script.date_part, script.sequence_part));
    Ok(scripts)
}
