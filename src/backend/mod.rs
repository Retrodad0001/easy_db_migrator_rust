/// What happened to one migration script.
pub(crate) mod run_migration_result_kind;

/// The SQL Server backend.
#[cfg(feature = "mssql")]
pub(crate) mod mssql;
/// The time a script ran, as SQL Server stores it.
#[cfg(feature = "mssql")]
pub(crate) mod mssql_executed_at;
/// The PostgreSQL backend.
#[cfg(feature = "postgres")]
pub(crate) mod postgres;
