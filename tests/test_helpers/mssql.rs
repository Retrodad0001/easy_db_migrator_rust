use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use easy_db_migrator_rust::DatabaseKind;
use testcontainers::ContainerAsync;
use testcontainers::GenericImage;
use testcontainers::ImageExt;
use testcontainers::core::WaitFor;
use testcontainers::runners::AsyncRunner;
use tiberius::{Client, Config, Query};
use time::OffsetDateTime;
use tokio::net::TcpStream;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

use super::{
    ActionReport, DatabaseAvailabilityKind, ScenarioOutcome, TrackingRow, apply_the_migrations,
    delete_the_database, expect_ok, migration_configuration, unique_database_name,
};

const DATABASE_NAME_PREFIX: &str = "testmssql";
const TEST_SCRIPTS: &str = "mssql/test_scripts";
const EXCLUDED_SCRIPT: &str = "20211230_001_CreateDB.sql";
const QUOTE_AND_BRACKET: &str = "]o'brien";

#[must_use]
pub(crate) async fn start_the_container() -> (ContainerAsync<GenericImage>, String) {
    const SA_PASSWORD: &str = "yourStrong(!)Password";
    const TEST_LABEL: &str = "easy_db_migrator_rust_mssql_test";

    let container = expect_ok(
        GenericImage::new("mcr.microsoft.com/mssql/server", "2022-CU27-ubuntu-22.04")
            .with_wait_for(WaitFor::message_on_stdout(
                "SQL Server is now ready for client connections",
            ))
            .with_wait_for(WaitFor::message_on_stdout("Recovery is complete"))
            .with_env_var("ACCEPT_EULA", "Y")
            .with_env_var("MSSQL_PID", "Developer")
            .with_env_var("MSSQL_SA_PASSWORD", SA_PASSWORD)
            .with_label(TEST_LABEL, "1")
            .start()
            .await,
        "failed to start mssql container",
    );

    let host = expect_ok(container.get_host().await, "failed to get host");
    let port = expect_ok(
        container.get_host_port_ipv4(1433).await,
        "failed to get port",
    );

    (
        container,
        format!(
            "Server=tcp:{host},{port};User Id=sa;Password={SA_PASSWORD};TrustServerCertificate=True;Encrypt=False;"
        ),
    )
}

#[must_use]
async fn connect(
    connection_string: &str,
    database_name: Option<&str>,
) -> Client<Compat<TcpStream>> {
    let mut config = expect_ok(
        Config::from_ado_string(connection_string),
        "invalid ado connection string",
    );
    if let Some(database_name) = database_name {
        config.database(database_name);
    }
    let tcp = expect_ok(
        TcpStream::connect(config.get_addr()).await,
        "failed to connect to mssql",
    );
    expect_ok(
        Client::connect(config, tcp.compat_write()).await,
        "failed to establish tds connection",
    )
}

/// Creates the database before the migrations run, so a test can start from an existing database.
pub(crate) async fn create_the_database(connection_string: &str, database_name: &str) {
    let mut client = connect(connection_string, None).await;
    let _execute_result = expect_ok(
        Query::new(format!("CREATE DATABASE [{database_name}]"))
            .execute(&mut client)
            .await,
        "failed to create the database up front",
    );
}

/// Runs a setup statement in the database, and panics when it fails.
pub(crate) async fn execute_in_the_database(
    connection_string: &str,
    database_name: &str,
    sql: &str,
) {
    let mut client = connect(connection_string, Some(database_name)).await;
    let _execute_result = expect_ok(
        Query::new(sql).execute(&mut client).await,
        "failed to run setup statement",
    );
}

/// Takes the database online or offline, so a test can make the migrations fail to connect.
pub(crate) async fn set_the_availability_of_the_database(
    connection_string: &str,
    database_name: &str,
    availability: DatabaseAvailabilityKind,
) {
    let mut client = connect(connection_string, None).await;
    let sql = match availability {
        DatabaseAvailabilityKind::Online => format!("ALTER DATABASE [{database_name}] SET ONLINE"),
        DatabaseAvailabilityKind::Offline => {
            format!("ALTER DATABASE [{database_name}] SET OFFLINE WITH ROLLBACK IMMEDIATE")
        }
    };
    let _execute_result = expect_ok(
        Query::new(sql).execute(&mut client).await,
        "failed to change whether the database is online",
    );
}

#[must_use]
pub(crate) async fn database_exists(connection_string: &str, database_name: &str) -> bool {
    let mut client = connect(connection_string, None).await;
    let mut query = Query::new("SELECT 1 FROM sys.databases WHERE name = @P1");
    query.bind(database_name);
    let stream = expect_ok(
        query.query(&mut client).await,
        "sys.databases should be readable, and it is not",
    );
    let row = expect_ok(
        stream.into_row().await,
        "the row should be collectable, and it is not",
    );
    row.is_some()
}

#[must_use]
pub(crate) async fn database_is_online(connection_string: &str, database_name: &str) -> bool {
    let mut client = connect(connection_string, None).await;
    let mut query = Query::new("SELECT state_desc FROM sys.databases WHERE name = @P1");
    query.bind(database_name);
    let stream = expect_ok(
        query.query(&mut client).await,
        "sys.databases should be readable, and it is not",
    );
    let row = expect_ok(
        stream.into_row().await,
        "the row should be collectable, and it is not",
    );
    row.and_then(|row| {
        row.get::<&str, _>("state_desc")
            .map(|state| state == "ONLINE")
    })
    .unwrap_or(false)
}

#[must_use]
pub(crate) async fn table_exists(
    connection_string: &str,
    database_name: &str,
    table_name: &str,
) -> bool {
    let mut client = connect(connection_string, Some(database_name)).await;
    let mut query = Query::new("SELECT 1 FROM sysobjects WHERE name = @P1 AND xtype = 'U'");
    query.bind(table_name);
    let stream = expect_ok(
        query.query(&mut client).await,
        "sysobjects should be readable, and it is not",
    );
    let row = expect_ok(
        stream.into_row().await,
        "the row should be collectable, and it is not",
    );
    row.is_some()
}

#[must_use]
pub(crate) async fn read_the_tables(connection_string: &str, database_name: &str) -> Vec<String> {
    let mut client = connect(connection_string, Some(database_name)).await;
    let stream = expect_ok(
        client
            .simple_query("SELECT name FROM sys.tables ORDER BY name")
            .await,
        "sys.tables should be readable, and it is not",
    );
    let rows = expect_ok(
        stream.into_first_result().await,
        "the table rows should be collectable, and they are not",
    );
    let mut names = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(name) = row.get::<&str, _>("name") else {
            panic!("every row should carry a name, and one does not");
        };
        names.push(name.to_string());
    }
    names
}

#[must_use]
pub(crate) async fn read_the_tracking_rows(
    connection_string: &str,
    database_name: &str,
) -> Vec<TrackingRow> {
    let mut client = connect(connection_string, Some(database_name)).await;
    let stream = expect_ok(
        client
            .simple_query("SELECT Filename, ExecutedAt, Version FROM DbMigrationsRun ORDER BY Id")
            .await,
        "the tracking table should be readable, and it is not",
    );
    let rows = expect_ok(
        stream.into_first_result().await,
        "the tracking rows should be collectable, and they are not",
    );
    let mut tracking_rows = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(filename) = row.get::<&str, _>("Filename") else {
            panic!("every tracking row should carry a Filename, and one does not");
        };
        let Some(executed_at) = row.get::<OffsetDateTime, _>("ExecutedAt") else {
            panic!("every tracking row should carry an ExecutedAt, and one does not");
        };
        let Some(version) = row.get::<&str, _>("Version") else {
            panic!("every tracking row should carry a Version, and one does not");
        };
        tracking_rows.push(TrackingRow {
            filename: filename.to_string(),
            executed_at,
            version: version.to_string(),
        });
    }
    tracking_rows
}

#[must_use]
async fn is_a_request_running(connection_string: &str, request_text: &str) -> bool {
    let mut client = connect(connection_string, None).await;
    let mut query = Query::new(
        "SELECT COUNT(*) FROM sys.dm_exec_requests AS r \
         CROSS APPLY sys.dm_exec_sql_text(r.sql_handle) AS t \
         WHERE t.text LIKE @P1 AND r.session_id <> @@SPID",
    );
    query.bind(format!("%{request_text}%"));
    let stream = expect_ok(
        query.query(&mut client).await,
        "the running requests should be readable, and they are not",
    );
    let row = expect_ok(
        stream.into_row().await,
        "the row should be collectable, and it is not",
    );
    row.and_then(|row| row.get::<i32, _>(0)).unwrap_or(0) > 0
}

/// Waits until the slow script is running on the server, then sets the cancel flag.
async fn cancel_once_the_slow_script_runs(connection_string: &str, is_cancelled: &AtomicBool) {
    const SLOW_REQUEST_TEXT: &str = "WAITFOR";
    let mut tries = 0_u32;
    while !is_a_request_running(connection_string, SLOW_REQUEST_TEXT).await {
        tries += 1;
        assert!(
            tries < 200,
            "the slow script should start within 10 s, and it does not"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    is_cancelled.store(true, Ordering::SeqCst);
}

/// Starts a server and picks a database name, ending in `database_name_suffix`, that does not
/// exist on it yet.
#[must_use]
async fn start_a_server_without_the_database(
    database_name_suffix: &str,
) -> (ContainerAsync<GenericImage>, String, String) {
    let (container, connection_string) = start_the_container().await;
    let database_name = format!(
        "{}{database_name_suffix}",
        unique_database_name(DATABASE_NAME_PREFIX)
    );
    assert!(
        !database_exists(&connection_string, &database_name).await,
        "the database should not exist before the action, and it does"
    );
    (container, connection_string, database_name)
}

/// Starts a server without the database, then runs the migrations of `scripts_directory` on it.
#[must_use]
async fn run_the_migrations_on_a_new_database(
    scripts_directory: &str,
    excluded_scripts: &[&str],
    is_cancelled: bool,
) -> ScenarioOutcome {
    let (container, connection_string, database_name) =
        start_a_server_without_the_database("").await;
    let configuration = migration_configuration(
        &connection_string,
        &database_name,
        scripts_directory,
        excluded_scripts,
    );
    let action = apply_the_migrations(
        DatabaseKind::Mssql,
        &configuration,
        &AtomicBool::new(is_cancelled),
    )
    .await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Given no database yet, when the migrations of the fixture scripts run, leaving one script out.
#[must_use]
pub(crate) async fn run_the_migrations_on_an_empty_database() -> ScenarioOutcome {
    run_the_migrations_on_a_new_database(TEST_SCRIPTS, &[EXCLUDED_SCRIPT], false).await
}

/// Given the fixture scripts were applied by a first run, when the migrations run again.
///
/// Returns the outcome of the second run and the report of the first run.
#[must_use]
pub(crate) async fn run_the_migrations_a_second_time() -> (ScenarioOutcome, ActionReport) {
    let (container, connection_string, database_name) =
        start_a_server_without_the_database("").await;
    let configuration = migration_configuration(
        &connection_string,
        &database_name,
        TEST_SCRIPTS,
        &[EXCLUDED_SCRIPT],
    );
    let first_run =
        apply_the_migrations(DatabaseKind::Mssql, &configuration, &AtomicBool::new(false)).await;
    assert_eq!(
        first_run.result,
        Ok(()),
        "the first run should succeed, and it reports {:?}",
        first_run.result
    );
    let rows = read_the_tracking_rows(&connection_string, &database_name).await;
    assert_eq!(
        rows.len(),
        2,
        "the first run should track both scripts, and it tracks {rows:#?}"
    );
    let action =
        apply_the_migrations(DatabaseKind::Mssql, &configuration, &AtomicBool::new(false)).await;
    (
        ScenarioOutcome {
            _container: container,
            connection_string,
            database_name,
            action,
        },
        first_run,
    )
}

/// Given the cancel flag is set before the start, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_with_the_cancel_flag_set() -> ScenarioOutcome {
    run_the_migrations_on_a_new_database(TEST_SCRIPTS, &[EXCLUDED_SCRIPT], true).await
}

/// Given a good script, a broken script and a script after it, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_with_a_failing_script() -> ScenarioOutcome {
    const FAILURE_SCRIPTS: &str = "mssql/test_scripts_failure";
    run_the_migrations_on_a_new_database(FAILURE_SCRIPTS, &[], false).await
}

/// Given a scripts directory that does not exist, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_with_a_missing_scripts_directory() -> ScenarioOutcome {
    const MISSING_SCRIPTS: &str = "mssql/does_not_exist";
    run_the_migrations_on_a_new_database(MISSING_SCRIPTS, &[], false).await
}

/// Given the database exists but is offline, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_on_an_offline_database() -> ScenarioOutcome {
    let (container, connection_string) = start_the_container().await;
    let database_name = unique_database_name(DATABASE_NAME_PREFIX);
    create_the_database(&connection_string, &database_name).await;
    set_the_availability_of_the_database(
        &connection_string,
        &database_name,
        DatabaseAvailabilityKind::Offline,
    )
    .await;
    assert!(
        database_exists(&connection_string, &database_name).await,
        "the database should exist before the run, and it does not"
    );
    assert!(
        !database_is_online(&connection_string, &database_name).await,
        "the database should be offline before the run, and it is online"
    );
    let configuration =
        migration_configuration(&connection_string, &database_name, TEST_SCRIPTS, &[]);
    let action =
        apply_the_migrations(DatabaseKind::Mssql, &configuration, &AtomicBool::new(false)).await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Starts a server without the database, a name ending in `database_name_suffix`, then deletes
/// it.
#[must_use]
async fn delete_a_new_database(database_name_suffix: &str) -> ScenarioOutcome {
    let (container, connection_string, database_name) =
        start_a_server_without_the_database(database_name_suffix).await;
    let configuration =
        migration_configuration(&connection_string, &database_name, TEST_SCRIPTS, &[]);
    let action = delete_the_database(DatabaseKind::Mssql, &configuration).await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Given the database does not exist, when the delete runs.
#[must_use]
pub(crate) async fn delete_a_database_that_does_not_exist() -> ScenarioOutcome {
    delete_a_new_database("").await
}

/// Given the database exists with a table of its own, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_on_a_database_with_data() -> ScenarioOutcome {
    let (container, connection_string) = start_the_container().await;
    let database_name = unique_database_name(DATABASE_NAME_PREFIX);
    create_the_database(&connection_string, &database_name).await;
    execute_in_the_database(
        &connection_string,
        &database_name,
        "CREATE TABLE marker_table (Id int IDENTITY(1,1) PRIMARY KEY)",
    )
    .await;
    assert!(
        database_exists(&connection_string, &database_name).await,
        "the database should exist before the run, and it does not"
    );
    assert!(
        table_exists(&connection_string, &database_name, "marker_table").await,
        "the marker table should exist before the run, and it does not"
    );
    assert!(
        !table_exists(&connection_string, &database_name, "DbMigrationsRun").await,
        "the tracking table should not exist before the run, and it does"
    );
    let configuration =
        migration_configuration(&connection_string, &database_name, TEST_SCRIPTS, &[]);
    let action =
        apply_the_migrations(DatabaseKind::Mssql, &configuration, &AtomicBool::new(false)).await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Given no database whose name holds a quote and a bracket, when the delete runs.
#[must_use]
pub(crate) async fn delete_a_database_with_a_quote_and_a_bracket_that_does_not_exist()
-> ScenarioOutcome {
    delete_a_new_database(QUOTE_AND_BRACKET).await
}

/// Given no database whose name holds a quote and a bracket, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_on_a_database_with_a_quote_and_a_bracket() -> ScenarioOutcome
{
    let (container, connection_string, database_name) =
        start_a_server_without_the_database(QUOTE_AND_BRACKET).await;
    let configuration = migration_configuration(
        &connection_string,
        &database_name,
        TEST_SCRIPTS,
        &[EXCLUDED_SCRIPT],
    );
    let action =
        apply_the_migrations(DatabaseKind::Mssql, &configuration, &AtomicBool::new(false)).await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Given a migrated database whose name holds a quote and a bracket, when the delete runs.
#[must_use]
pub(crate) async fn delete_a_migrated_database_with_a_quote_and_a_bracket() -> ScenarioOutcome {
    let (container, connection_string, database_name) =
        start_a_server_without_the_database(QUOTE_AND_BRACKET).await;
    let configuration = migration_configuration(
        &connection_string,
        &database_name,
        TEST_SCRIPTS,
        &[EXCLUDED_SCRIPT],
    );
    let run =
        apply_the_migrations(DatabaseKind::Mssql, &configuration, &AtomicBool::new(false)).await;
    assert_eq!(
        run.result,
        Ok(()),
        "the run should succeed, and it reports {:?}",
        run.result
    );
    assert!(
        database_exists(&connection_string, &database_name).await,
        "the database should exist before the delete, and it does not"
    );
    let action = delete_the_database(DatabaseKind::Mssql, &configuration).await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Given a slow first script and a later script, when the run is cancelled while the slow script runs.
#[must_use]
pub(crate) async fn cancel_the_run_during_the_slow_first_script() -> ScenarioOutcome {
    const CANCEL_SCRIPTS: &str = "mssql/test_scripts_cancel";
    let (container, connection_string, database_name) =
        start_a_server_without_the_database("").await;
    let configuration =
        migration_configuration(&connection_string, &database_name, CANCEL_SCRIPTS, &[]);
    let is_cancelled = AtomicBool::new(false);
    let (action, ()) = tokio::join!(
        Box::pin(apply_the_migrations(
            DatabaseKind::Mssql,
            &configuration,
            &is_cancelled
        )),
        cancel_once_the_slow_script_runs(&connection_string, &is_cancelled)
    );
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}
