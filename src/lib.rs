//! Database migration library for PostgreSQL and SQL Server.
//!
//! Each backend is a Cargo feature: `postgres` and `mssql`. There is no default
//! feature, so a consumer names the backend it wants and the other backend's
//! driver stays out of the build entirely. Naming both is allowed; naming
//! neither is a build error.

#[cfg(not(any(feature = "postgres", feature = "mssql")))]
compile_error!(
    "easy_db_migrator_rust needs at least one backend feature enabled: \"postgres\", \"mssql\", or both"
);

/// The code that talks to each database server, one module per backend.
mod backend;
/// The kind of database server a migration runs against.
mod database_kind;
/// The errors a migration can return.
mod error_kind;
/// The configuration of a migration run.
mod migration_configuration;
/// Runs the migration scripts and deletes databases.
mod migrator;
/// How a run of the migration scripts ended.
mod run_outcome_kind;
/// A migration script and the checks on its filename.
mod script;

pub use database_kind::DatabaseKind;
pub use error_kind::ErrorKind;
pub use migration_configuration::MigrationConfiguration;
pub use migrator::{try_apply_migrations, try_delete_database_if_exists};

/// The version of this crate, written to the tracking table with each script it runs.
pub(crate) const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
