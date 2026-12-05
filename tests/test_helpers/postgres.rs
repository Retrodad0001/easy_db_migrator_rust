use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use easy_db_migrator_rust::{DatabaseKind, MigrationConfiguration};
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection, Row};
use testcontainers::ContainerAsync;
use testcontainers::GenericImage;
use testcontainers::ImageExt;
use testcontainers::core::WaitFor;
use testcontainers::runners::AsyncRunner;

use super::{
    ActionReport, DatabaseAvailabilityKind, ScenarioOutcome, TrackingRow, apply_the_migrations,
    delete_the_database, expect_ok, migration_configuration, unique_database_name,
};

const DATABASE_NAME_PREFIX: &str = "testpostgres";
const TEST_SCRIPTS: &str = "postgres/test_scripts";
const EXCLUDED_SCRIPT: &str = "20211230_001_DoStuffScript.sql";

#[must_use]
pub(crate) async fn start_the_container() -> (ContainerAsync<GenericImage>, String) {
    const TEST_LABEL: &str = "easy_db_migrator_rust_postgres_test";

    let container = expect_ok(
        GenericImage::new("postgres", "17-alpine")
            .with_wait_for(WaitFor::message_on_stderr(
                "database system is ready to accept connections",
            ))
            .with_env_var("POSTGRES_DB", "postgres")
            .with_env_var("POSTGRES_USER", "postgres")
            .with_env_var("POSTGRES_PASSWORD", "postgres")
            .with_label(TEST_LABEL, "1")
            .start()
            .await,
        "failed to start postgres container",
    );
    let host = expect_ok(container.get_host().await, "failed to get host");
    let port = expect_ok(
        container.get_host_port_ipv4(5432).await,
        "failed to get port",
    );

    (
        container,
        format!("postgres://postgres:postgres@{host}:{port}"),
    )
}

#[must_use]
async fn connect(connection_string: &str, database_name: &str) -> PgConnection {
    let pg_connect_options = expect_ok(
        PgConnectOptions::from_str(connection_string),
        "invalid postgres connection string",
    )
    .database(database_name);
    expect_ok(
        PgConnection::connect_with(&pg_connect_options).await,
        "failed to connect to postgres",
    )
}

/// Creates the database before the migrations run, so a test can start from an existing database.
pub(crate) async fn create_the_database(connection_string: &str, database_name: &str) {
    let mut connection = connect(connection_string, "postgres").await;
    let _execute_result = expect_ok(
        connection
            .execute(AssertSqlSafe(format!(
                "CREATE DATABASE \"{database_name}\""
            )))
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
    let mut connection = connect(connection_string, database_name).await;
    let _execute_result = expect_ok(
        connection.execute(AssertSqlSafe(sql.to_string())).await,
        "failed to run setup statement",
    );
}

/// Lets the database accept connections or refuse them, so a test can make the migrations fail to connect.
pub(crate) async fn set_the_availability_of_the_database(
    connection_string: &str,
    database_name: &str,
    availability: DatabaseAvailabilityKind,
) {
    let allow_connections = match availability {
        DatabaseAvailabilityKind::Online => "true",
        DatabaseAvailabilityKind::Offline => "false",
    };
    let mut connection = connect(connection_string, "postgres").await;
    let _execute_result = expect_ok(
        connection
            .execute(AssertSqlSafe(format!(
                "ALTER DATABASE \"{database_name}\" WITH ALLOW_CONNECTIONS {allow_connections}"
            )))
            .await,
        "failed to change whether the database accepts connections",
    );
}

#[must_use]
pub(crate) async fn database_exists(connection_string: &str, database_name: &str) -> bool {
    let mut connection = connect(connection_string, "postgres").await;
    let found: Option<i32> = expect_ok(
        sqlx::query_scalar("SELECT 1 FROM pg_database WHERE datname = $1")
            .bind(database_name)
            .fetch_optional(&mut connection)
            .await,
        "pg_database should be readable, and it is not",
    );
    found.is_some()
}

#[must_use]
pub(crate) async fn database_accepts_connections(
    connection_string: &str,
    database_name: &str,
) -> bool {
    let mut connection = connect(connection_string, "postgres").await;
    let accepting: Option<bool> = expect_ok(
        sqlx::query_scalar("SELECT datallowconn FROM pg_database WHERE datname = $1")
            .bind(database_name)
            .fetch_optional(&mut connection)
            .await,
        "pg_database should be readable, and it is not",
    );
    accepting == Some(true)
}

#[must_use]
pub(crate) async fn table_exists(
    connection_string: &str,
    database_name: &str,
    table_name: &str,
) -> bool {
    let mut connection = connect(connection_string, database_name).await;
    let regclass: Option<String> = expect_ok(
        sqlx::query_scalar("SELECT to_regclass($1)::text")
            .bind(table_name)
            .fetch_one(&mut connection)
            .await,
        "to_regclass should answer, and it does not",
    );
    regclass.is_some()
}

#[must_use]
pub(crate) async fn read_the_tables(connection_string: &str, database_name: &str) -> Vec<String> {
    let mut connection = connect(connection_string, database_name).await;
    let rows = expect_ok(
        sqlx::query(
            "SELECT tablename FROM pg_catalog.pg_tables WHERE schemaname = 'public' ORDER BY tablename",
        )
        .fetch_all(&mut connection)
        .await,
        "pg_tables should be readable, and it is not",
    );
    rows.iter().map(|row| row.get("tablename")).collect()
}

#[must_use]
pub(crate) async fn read_the_tracking_rows(
    connection_string: &str,
    database_name: &str,
) -> Vec<TrackingRow> {
    let mut connection = connect(connection_string, database_name).await;
    let rows = expect_ok(
        sqlx::query("SELECT filename, executed_at, version FROM DbMigrationsRun ORDER BY id")
            .fetch_all(&mut connection)
            .await,
        "the tracking table should be readable, and it is not",
    );
    rows.iter()
        .map(|row| TrackingRow {
            filename: row.get("filename"),
            executed_at: row.get("executed_at"),
            version: row.get("version"),
        })
        .collect()
}

#[must_use]
async fn is_a_query_running(connection_string: &str, query_text: &str) -> bool {
    let mut connection = connect(connection_string, "postgres").await;
    let running: i64 = expect_ok(
        sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE query LIKE $1 AND pid <> pg_backend_pid()",
        )
        .bind(format!("%{query_text}%"))
        .fetch_one(&mut connection)
        .await,
        "pg_stat_activity should be readable, and it is not",
    );
    running > 0
}

/// Waits until the slow script is running on the server, then sets the cancel flag.
async fn cancel_once_the_slow_script_runs(connection_string: &str, is_cancelled: &AtomicBool) {
    const SLOW_QUERY_TEXT: &str = "pg_sleep";
    let mut tries = 0_u32;
    while !is_a_query_running(connection_string, SLOW_QUERY_TEXT).await {
        tries += 1;
        assert!(
            tries < 200,
            "the slow script should start within 10 s, and it does not"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    is_cancelled.store(true, Ordering::SeqCst);
}

/// Starts a server and picks a database name that does not exist on it yet.
#[must_use]
async fn start_a_server_without_the_database() -> (ContainerAsync<GenericImage>, String, String) {
    let (container, connection_string) = start_the_container().await;
    let database_name = unique_database_name(DATABASE_NAME_PREFIX);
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
    let (container, connection_string, database_name) = start_a_server_without_the_database().await;
    let configuration = migration_configuration(
        &connection_string,
        &database_name,
        scripts_directory,
        excluded_scripts,
    );
    let action = apply_the_migrations(
        DatabaseKind::Postgresql,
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
    let (container, connection_string, database_name) = start_a_server_without_the_database().await;
    let configuration = migration_configuration(
        &connection_string,
        &database_name,
        TEST_SCRIPTS,
        &[EXCLUDED_SCRIPT],
    );
    let first_run = apply_the_migrations(
        DatabaseKind::Postgresql,
        &configuration,
        &AtomicBool::new(false),
    )
    .await;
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
    let action = apply_the_migrations(
        DatabaseKind::Postgresql,
        &configuration,
        &AtomicBool::new(false),
    )
    .await;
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
    const FAILURE_SCRIPTS: &str = "postgres/test_scripts_failure";
    run_the_migrations_on_a_new_database(FAILURE_SCRIPTS, &[], false).await
}

/// Given a scripts directory that does not exist, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_with_a_missing_scripts_directory() -> ScenarioOutcome {
    const MISSING_SCRIPTS: &str = "postgres/does_not_exist";
    run_the_migrations_on_a_new_database(MISSING_SCRIPTS, &[], false).await
}

/// Given the database exists but refuses connections, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_on_a_database_that_refuses_connections() -> ScenarioOutcome {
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
        !database_accepts_connections(&connection_string, &database_name).await,
        "the database should refuse connections before the run, and it accepts them"
    );
    let configuration =
        migration_configuration(&connection_string, &database_name, TEST_SCRIPTS, &[]);
    let action = apply_the_migrations(
        DatabaseKind::Postgresql,
        &configuration,
        &AtomicBool::new(false),
    )
    .await;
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
    let (container, connection_string, database_name) = start_a_server_without_the_database().await;
    let configuration =
        migration_configuration(&connection_string, &database_name, TEST_SCRIPTS, &[]);
    let action = delete_the_database(DatabaseKind::Postgresql, &configuration).await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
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
        "CREATE TABLE marker_table (id integer PRIMARY KEY)",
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
        !table_exists(&connection_string, &database_name, "dbmigrationsrun").await,
        "the tracking table should not exist before the run, and it does"
    );
    let configuration =
        migration_configuration(&connection_string, &database_name, TEST_SCRIPTS, &[]);
    let action = apply_the_migrations(
        DatabaseKind::Postgresql,
        &configuration,
        &AtomicBool::new(false),
    )
    .await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Given a connection string that names a database and carries a query, when the delete runs.
#[must_use]
pub(crate) async fn delete_with_a_database_and_a_query_in_the_connection_string() -> ScenarioOutcome
{
    let (container, connection_string, database_name) = start_a_server_without_the_database().await;
    let configuration = migration_configuration(
        &format!("{connection_string}/postgres?sslmode=disable"),
        &database_name,
        TEST_SCRIPTS,
        &[EXCLUDED_SCRIPT],
    );
    let action = delete_the_database(DatabaseKind::Postgresql, &configuration).await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Given a connection string that names a database and carries a query, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_with_a_database_and_a_query_in_the_connection_string()
-> ScenarioOutcome {
    let (container, connection_string, database_name) = start_a_server_without_the_database().await;
    let configuration = migration_configuration(
        &format!("{connection_string}/postgres?sslmode=disable"),
        &database_name,
        TEST_SCRIPTS,
        &[EXCLUDED_SCRIPT],
    );
    let action = apply_the_migrations(
        DatabaseKind::Postgresql,
        &configuration,
        &AtomicBool::new(false),
    )
    .await;
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// The configuration of a run against an address where no server answers.
#[must_use]
fn configuration_without_a_server() -> MigrationConfiguration {
    const ADDRESS_WITHOUT_A_SERVER: &str = "127.0.0.1:1";
    assert!(
        std::net::TcpStream::connect(ADDRESS_WITHOUT_A_SERVER).is_err(),
        "no server should answer on {ADDRESS_WITHOUT_A_SERVER}, and one does"
    );
    migration_configuration(
        &format!("postgres://postgres:postgres@{ADDRESS_WITHOUT_A_SERVER}"),
        DATABASE_NAME_PREFIX,
        TEST_SCRIPTS,
        &[],
    )
}

/// Given no server answers on the address of the connection string, when the delete runs.
#[must_use]
pub(crate) async fn delete_on_a_server_that_does_not_answer() -> ActionReport {
    let configuration = configuration_without_a_server();
    delete_the_database(DatabaseKind::Postgresql, &configuration).await
}

/// Given no server answers on the address of the connection string, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_on_a_server_that_does_not_answer() -> ActionReport {
    let configuration = configuration_without_a_server();
    apply_the_migrations(
        DatabaseKind::Postgresql,
        &configuration,
        &AtomicBool::new(false),
    )
    .await
}

/// Given a scripts directory that holds a folder next to a script, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_with_a_folder_in_the_scripts_directory() -> ScenarioOutcome {
    const SCRIPTS_WITH_A_FOLDER: &str = "postgres/test_scripts_with_folder";
    run_the_migrations_on_a_new_database(SCRIPTS_WITH_A_FOLDER, &[], false).await
}

/// Given a slow first script and a later script, when the run is cancelled while the slow script runs.
#[must_use]
pub(crate) async fn cancel_the_run_during_the_slow_first_script() -> ScenarioOutcome {
    const CANCEL_SCRIPTS: &str = "postgres/test_scripts_cancel";
    let (container, connection_string, database_name) = start_a_server_without_the_database().await;
    let configuration =
        migration_configuration(&connection_string, &database_name, CANCEL_SCRIPTS, &[]);
    let is_cancelled = AtomicBool::new(false);
    let (action, ()) = tokio::join!(
        apply_the_migrations(DatabaseKind::Postgresql, &configuration, &is_cancelled),
        cancel_once_the_slow_script_runs(&connection_string, &is_cancelled)
    );
    ScenarioOutcome {
        _container: container,
        connection_string,
        database_name,
        action,
    }
}

/// Given a script that is not UTF-8, when the migrations run.
#[must_use]
pub(crate) async fn run_the_migrations_with_a_script_that_is_not_utf8() -> ScenarioOutcome {
    const NOT_UTF8_SCRIPTS: &str = "postgres/test_scripts_not_utf8";
    run_the_migrations_on_a_new_database(NOT_UTF8_SCRIPTS, &[], false).await
}
