use std::sync::atomic::{AtomicBool, Ordering};

use tiberius::{Client, Config, Query};
use time::OffsetDateTime;
use tokio::net::TcpStream;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};
use tracing::error;

use crate::{
    CRATE_VERSION,
    backend::{
        mssql_executed_at::MssqlExecutedAt, run_migration_result_kind::RunMigrationResultKind,
    },
    error_kind::ErrorKind,
    migration_configuration::MigrationConfiguration,
    script::Script,
};

/// The table that lists every script that ran, with the time it ran and the crate version.
const TRACKING_TABLE: &str = "DbMigrationsRun";

/// Connects to the server with the connection string as it is, to create or drop the target database.
async fn try_connect_admin(
    migration_configuration: &MigrationConfiguration,
) -> Result<Client<Compat<TcpStream>>, ErrorKind> {
    let config = Config::from_ado_string(&migration_configuration.connection_string)?;
    try_connect(config).await
}

/// Connects to the target database of the configuration.
async fn try_connect_target(
    migration_configuration: &MigrationConfiguration,
) -> Result<Client<Compat<TcpStream>>, ErrorKind> {
    let mut config = Config::from_ado_string(&migration_configuration.connection_string)?;
    config.database(&migration_configuration.database_name);
    try_connect(config).await
}

/// Opens a TCP connection to the server and logs in.
async fn try_connect(config: Config) -> Result<Client<Compat<TcpStream>>, ErrorKind> {
    let tcp_stream = TcpStream::connect(config.get_addr()).await?;
    tcp_stream.set_nodelay(true)?;
    Ok(Client::connect(config, tcp_stream.compat_write()).await?)
}

/// The database name quoted for use in SQL, with the quote character inside it doubled.
#[must_use]
#[inline]
fn determine_the_quoted_database_name(migration_configuration: &MigrationConfiguration) -> String {
    format!(
        "[{}]",
        migration_configuration.database_name.replace(']', "]]")
    )
}

/// The query that drops the database when it exists.
#[must_use]
#[inline]
fn determine_the_drop_database_query(migration_configuration: &MigrationConfiguration) -> String {
    let quoted_database_name = determine_the_quoted_database_name(migration_configuration);
    format!(
        "IF EXISTS (SELECT * FROM sys.databases WHERE name = @P1)
         BEGIN
            ALTER DATABASE {quoted_database_name} SET OFFLINE WITH ROLLBACK IMMEDIATE;
            ALTER DATABASE {quoted_database_name} SET ONLINE;
            DROP DATABASE {quoted_database_name};
         END"
    )
}

/// The query that creates the database.
#[must_use]
#[inline]
fn determine_the_create_database_query(migration_configuration: &MigrationConfiguration) -> String {
    format!(
        "IF NOT EXISTS (SELECT * FROM sys.databases WHERE name = @P1)
         BEGIN
            CREATE DATABASE {}
         END",
        determine_the_quoted_database_name(migration_configuration)
    )
}

/// Drops the database of the configuration when it exists.
pub(crate) async fn try_delete_database_if_exists(
    migration_configuration: &MigrationConfiguration,
) -> Result<(), ErrorKind> {
    let mut client = try_connect_admin(migration_configuration).await?;
    let mut query = Query::new(determine_the_drop_database_query(migration_configuration));
    query.bind(migration_configuration.database_name.as_str());
    let _execute_result = query.execute(&mut client).await?;
    Ok(())
}

/// Creates the database of the configuration when it does not exist yet.
pub(crate) async fn try_create_database_if_missing(
    migration_configuration: &MigrationConfiguration,
) -> Result<(), ErrorKind> {
    let mut client = try_connect_admin(migration_configuration).await?;
    let mut query = Query::new(determine_the_create_database_query(migration_configuration));
    query.bind(migration_configuration.database_name.as_str());
    let _execute_result = query.execute(&mut client).await?;
    Ok(())
}

/// Creates the tracking table in the target database when it does not exist yet.
pub(crate) async fn try_ensure_tracking_table(
    migration_configuration: &MigrationConfiguration,
) -> Result<(), ErrorKind> {
    let mut client = try_connect_target(migration_configuration).await?;
    let query = format!(
        "IF NOT EXISTS (SELECT * FROM sysobjects WHERE name = '{TRACKING_TABLE}' AND xtype = 'U')
         BEGIN
            CREATE TABLE {TRACKING_TABLE} (
                Id INT IDENTITY(1,1) PRIMARY KEY,
                ExecutedAt DATETIMEOFFSET NOT NULL,
                Filename NVARCHAR(255) NOT NULL UNIQUE,
                Version NVARCHAR(20) NOT NULL
            )
         END"
    );
    let _create_result = Query::new(query).execute(&mut client).await?;
    Ok(())
}

/// Runs one script in a transaction and adds it to the tracking table, unless the cancel flag is set or the script is already in the tracking table.
pub(crate) async fn try_run_script(
    migration_configuration: &MigrationConfiguration,
    script: &Script,
    date_time: OffsetDateTime,
    is_cancelled: &AtomicBool,
) -> Result<RunMigrationResultKind, ErrorKind> {
    if is_cancelled.load(Ordering::SeqCst) {
        return Ok(RunMigrationResultKind::MigrationWasCancelled);
    }

    let mut client = try_connect_target(migration_configuration).await?;

    let mut already_run_query = Query::new(format!(
        "SELECT Id FROM {TRACKING_TABLE} WHERE Filename = @P1"
    ));
    already_run_query.bind(script.filename.as_str());
    let already_run = already_run_query
        .query(&mut client)
        .await?
        .into_row()
        .await?
        .is_some();

    if already_run {
        return Ok(RunMigrationResultKind::ScriptSkippedBecauseAlreadyRun);
    }

    let run_result = try_run_script_in_transaction(&mut client, script, date_time).await;

    if run_result.is_err()
        && let Err(error) = client
            .simple_query("IF @@TRANCOUNT > 0 ROLLBACK TRANSACTION")
            .await
    {
        error!(
            %error,
            filename = script.filename.as_str(),
            "rollback after the failed script executed with errors"
        );
    }

    run_result?;
    Ok(RunMigrationResultKind::MigrationScriptExecuted)
}

/// Runs the script and adds it to the tracking table in one transaction, so both happen or neither does.
async fn try_run_script_in_transaction(
    client: &mut Client<Compat<TcpStream>>,
    script: &Script,
    date_time: OffsetDateTime,
) -> Result<(), ErrorKind> {
    let _begin_results = client
        .simple_query("BEGIN TRANSACTION")
        .await?
        .into_results()
        .await?;
    let _script_result = Query::new(script.content.as_str()).execute(client).await?;
    let mut insert_query = Query::new(format!(
        "INSERT INTO {TRACKING_TABLE} (ExecutedAt, Filename, Version) VALUES (@P1, @P2, @P3)"
    ));
    insert_query.bind(MssqlExecutedAt(date_time));
    insert_query.bind(script.filename.as_str());
    insert_query.bind(CRATE_VERSION);
    let _insert_result = insert_query.execute(client).await?;
    let _commit_results = client
        .simple_query("COMMIT TRANSACTION")
        .await?
        .into_results()
        .await?;
    Ok(())
}
