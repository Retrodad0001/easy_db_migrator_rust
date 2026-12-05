#[cfg(feature = "mssql")]
pub(crate) mod mssql;
#[cfg(feature = "postgres")]
pub(crate) mod postgres;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use easy_db_migrator_rust::{
    DatabaseKind, MigrationConfiguration, try_apply_migrations, try_delete_database_if_exists,
};
use testcontainers::{ContainerAsync, GenericImage};
use time::OffsetDateTime;

/// Whether a database lets clients connect to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DatabaseAvailabilityKind {
    /// Clients can connect to the database.
    Online,
    /// The database refuses connections.
    Offline,
}

/// What an action reported, and the moments just before it started and just after it ended.
pub(crate) struct ActionReport {
    pub(crate) result: Result<(), String>,
    pub(crate) started_at: OffsetDateTime,
    pub(crate) ended_at: OffsetDateTime,
}

/// The server a scenario ran its action against, kept running while the test reads the result,
/// the database the action worked on, and what the action reported.
pub(crate) struct ScenarioOutcome {
    pub(crate) _container: ContainerAsync<GenericImage>,
    pub(crate) connection_string: String,
    pub(crate) database_name: String,
    pub(crate) action: ActionReport,
}

/// One row of the tracking table `DbMigrationsRun`.
#[derive(Debug)]
pub(crate) struct TrackingRow {
    pub(crate) filename: String,
    pub(crate) executed_at: OffsetDateTime,
    pub(crate) version: String,
}

#[must_use]
pub(crate) fn expect_ok<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{context}: {error:?}"),
    }
}

/// A database name that no earlier run has used.
#[must_use]
pub(crate) fn unique_database_name(prefix: &str) -> String {
    let nanos = expect_ok(
        SystemTime::now().duration_since(UNIX_EPOCH),
        "the clock should be after the epoch, and it is not",
    )
    .subsec_nanos();
    format!("{prefix}{}{nanos}", std::process::id())
}

/// The configuration of a run on the scripts in `tests/fixtures/<scripts_directory>`.
#[must_use]
pub(crate) fn migration_configuration(
    connection_string: &str,
    database_name: &str,
    scripts_directory: &str,
    excluded_scripts: &[&str],
) -> MigrationConfiguration {
    expect_ok(
        MigrationConfiguration::new(
            connection_string,
            database_name,
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(scripts_directory),
            excluded_scripts.iter().copied().map(String::from),
        ),
        "the migration configuration should be valid, and it is not",
    )
}

/// Runs the migrations and reports what the run returned.
#[must_use]
pub(crate) async fn apply_the_migrations(
    database_kind: DatabaseKind,
    configuration: &MigrationConfiguration,
    is_cancelled: &AtomicBool,
) -> ActionReport {
    let started_at = OffsetDateTime::now_utc();
    let result = try_apply_migrations(database_kind, configuration, is_cancelled)
        .await
        .map_err(|error| error.to_string());
    let ended_at = OffsetDateTime::now_utc();
    ActionReport {
        result,
        started_at,
        ended_at,
    }
}

/// Deletes the database and reports what the delete returned.
#[must_use]
pub(crate) async fn delete_the_database(
    database_kind: DatabaseKind,
    configuration: &MigrationConfiguration,
) -> ActionReport {
    let started_at = OffsetDateTime::now_utc();
    let result = try_delete_database_if_exists(database_kind, configuration)
        .await
        .map_err(|error| error.to_string());
    let ended_at = OffsetDateTime::now_utc();
    ActionReport {
        result,
        started_at,
        ended_at,
    }
}
