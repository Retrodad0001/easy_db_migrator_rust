//! Integration tests that run the migrations against PostgreSQL and SQL Server in test containers.

#![allow(clippy::panic, reason = "a test fails by panicking")]

mod test_helpers;

use test_helpers::{DatabaseAvailabilityKind, TrackingRow};
use tracing_test::traced_test;

#[cfg(feature = "postgres")]
use test_helpers::postgres;

#[cfg(feature = "mssql")]
use test_helpers::mssql;

const DEBUG: &str = "DEBUG";
const WARN: &str = "WARN";
const ERROR: &str = "ERROR";
const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

const DELETE_SUCCEEDED: &str = "DeleteDatabaseIfExistAsync has executed";
const DELETE_FAILED: &str = "DeleteDatabaseIfExistAsync executed with error";
const CANCELLED_FROM_THE_OUTSIDE: &str = "migration process was canceled from the outside";
const CANCELLED: &str = "migration process was canceled";
const SETUP_DATABASE_SUCCEEDED: &str = "setup database executed successfully";
const SETUP_DATABASE_FAILED: &str = "setup database executed with errors";
const SETUP_TRACKING_TABLE_SUCCEEDED: &str = "setup versioning table executed successfully";
const SETUP_TRACKING_TABLE_FAILED: &str = "setup versioning table executed with errors";
const SCRIPTS_NOT_LOADED: &str =
    "One or more scripts could not be loaded, is the sequence patterns correct?";
const SCRIPT_WAS_RUN: &str = "script was run";
const SCRIPT_WAS_ALREADY_RUN: &str = "script was not run because script was already executed";
const SCRIPT_FAILED: &str = "script was not completed due to exception";
const SCRIPT_WAS_SKIPPED: &str = "script was skipped due to exception in previous script";
const MIGRATION_SUCCEEDED: &str = "migration process executed successfully";
const MIGRATION_FAILED: &str = "migration process executed with errors";

#[cfg(feature = "postgres")]
const POSTGRES_EXCLUDED_SCRIPT: &str = "20211230_001_DoStuffScript.sql";
#[cfg(feature = "postgres")]
const POSTGRES_FIRST_SCRIPT: &str = "20211230_002_Script2p.sql";
#[cfg(feature = "postgres")]
const POSTGRES_SECOND_SCRIPT: &str = "20211231_001_Script1p.sql";
#[cfg(feature = "postgres")]
const POSTGRES_TRACKING_TABLE: &str = "dbmigrationsrun";
#[cfg(feature = "postgres")]
const CUSTOMERS: &str = "customers";
#[cfg(feature = "postgres")]
const DISTRIBUTORS: &str = "distributors";
#[cfg(feature = "postgres")]
const SCHOOLS: &str = "schools";

#[cfg(feature = "mssql")]
const MSSQL_EXCLUDED_SCRIPT: &str = "20211230_001_CreateDB.sql";
#[cfg(feature = "mssql")]
const MSSQL_FIRST_SCRIPT: &str = "20211230_002_Script2.sql";
#[cfg(feature = "mssql")]
const MSSQL_SECOND_SCRIPT: &str = "20211231_001_Script1.sql";
#[cfg(feature = "mssql")]
const MSSQL_TRACKING_TABLE: &str = "DbMigrationsRun";
#[cfg(feature = "mssql")]
const BB: &str = "bb";
#[cfg(feature = "mssql")]
const AA: &str = "aa";
#[cfg(feature = "mssql")]
const PLACEHOLDER: &str = "placeholder";

const MARKER_TABLE: &str = "marker_table";
const SLOW_TABLE: &str = "slow_table";
const LATER_TABLE: &str = "later_table";

/// Checks that one captured log line holds every text of `expected` at `level`.
fn check_a_log_line_holds(lines: &[&str], expected: &[&str], level: &str) -> Result<(), String> {
    let level_marker = format!(" {level} ");
    let matching: Vec<&&str> = lines
        .iter()
        .filter(|line| expected.iter().all(|text| line.contains(text)))
        .collect();
    if matching
        .iter()
        .any(|line| line.contains(level_marker.as_str()))
    {
        Ok(())
    } else {
        Err(format!(
            "the log should hold {expected:?} at {level}, and it holds {matching:?}"
        ))
    }
}

/// Checks that exactly `count` captured log lines hold every text of `expected` at `level`.
fn check_log_lines_hold(
    lines: &[&str],
    expected: &[&str],
    level: &str,
    count: usize,
) -> Result<(), String> {
    let level_marker = format!(" {level} ");
    let matching: Vec<&&str> = lines
        .iter()
        .filter(|line| {
            line.contains(level_marker.as_str()) && expected.iter().all(|text| line.contains(text))
        })
        .collect();
    if matching.len() == count {
        Ok(())
    } else {
        Err(format!(
            "the log should hold {expected:?} at {level} {count} times, and it holds {matching:?}"
        ))
    }
}

/// The filenames of the tracking rows, in the order of the rows.
#[must_use]
fn filenames_of(rows: &[TrackingRow]) -> Vec<&str> {
    rows.iter().map(|row| row.filename.as_str()).collect()
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_run_succeeds() {
    let outcome = postgres::run_the_migrations_on_an_empty_database().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_log_holds_that_the_database_is_set_up()
 {
    let _outcome = postgres::run_the_migrations_on_an_empty_database().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SETUP_DATABASE_SUCCEEDED], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_log_holds_that_the_first_script_was_run()
 {
    let _outcome = postgres::run_the_migrations_on_an_empty_database().await;
    logs_assert(|lines: &[&str]| {
        check_a_log_line_holds(lines, &[SCRIPT_WAS_RUN, POSTGRES_FIRST_SCRIPT], DEBUG)
    });
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_log_holds_that_the_second_script_was_run()
 {
    let _outcome = postgres::run_the_migrations_on_an_empty_database().await;
    logs_assert(|lines: &[&str]| {
        check_a_log_line_holds(lines, &[SCRIPT_WAS_RUN, POSTGRES_SECOND_SCRIPT], DEBUG)
    });
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let _outcome = postgres::run_the_migrations_on_an_empty_database().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_SUCCEEDED], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_tracking_table_names_both_scripts_in_order()
 {
    let outcome = postgres::run_the_migrations_on_an_empty_database().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    assert_eq!(
        filenames,
        [POSTGRES_FIRST_SCRIPT, POSTGRES_SECOND_SCRIPT],
        "the tracking table should name {POSTGRES_FIRST_SCRIPT} and {POSTGRES_SECOND_SCRIPT} in order, and it names {filenames:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_every_tracking_row_is_stamped_during_the_run()
 {
    let outcome = postgres::run_the_migrations_on_an_empty_database().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty()
            && rows
                .iter()
                .all(|row| outcome.action.started_at <= row.executed_at
                    && row.executed_at <= outcome.action.ended_at),
        "every tracking row should be stamped during the run, between {} and {}, and the rows are {rows:#?}",
        outcome.action.started_at,
        outcome.action.ended_at
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_every_tracking_row_carries_the_crate_version()
 {
    let outcome = postgres::run_the_migrations_on_an_empty_database().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty() && rows.iter().all(|row| row.version == CRATE_VERSION),
        "every tracking row should carry the crate version {CRATE_VERSION}, and the rows are {rows:#?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_table_of_the_first_script_exists()
 {
    let outcome = postgres::run_the_migrations_on_an_empty_database().await;
    assert!(
        postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            CUSTOMERS
        )
        .await,
        "{CUSTOMERS} should have been created by {POSTGRES_FIRST_SCRIPT}, and it does not exist"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_table_of_the_second_script_exists()
 {
    let outcome = postgres::run_the_migrations_on_an_empty_database().await;
    assert!(
        postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            DISTRIBUTORS
        )
        .await,
        "{DISTRIBUTORS} should have been created by {POSTGRES_SECOND_SCRIPT}, and it does not exist"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_migrations_run_then_the_table_of_the_excluded_script_does_not_exist()
 {
    let outcome = postgres::run_the_migrations_on_an_empty_database().await;
    assert!(
        !postgres::table_exists(&outcome.connection_string, &outcome.database_name, SCHOOLS).await,
        "{SCHOOLS} should not exist because {POSTGRES_EXCLUDED_SCRIPT} was excluded, and it exists"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_run_succeeds()
 {
    let (outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the second run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_log_holds_that_the_database_is_set_up()
 {
    let (_outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    logs_assert(|lines: &[&str]| {
        check_log_lines_hold(lines, &[SETUP_DATABASE_SUCCEEDED], DEBUG, 2)
    });
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_log_holds_that_the_tracking_table_is_set_up()
 {
    let (_outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    logs_assert(|lines: &[&str]| {
        check_log_lines_hold(lines, &[SETUP_TRACKING_TABLE_SUCCEEDED], DEBUG, 2)
    });
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_log_holds_that_the_scripts_were_already_run()
 {
    let (_outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPT_WAS_ALREADY_RUN], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let (_outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    logs_assert(|lines: &[&str]| check_log_lines_hold(lines, &[MIGRATION_SUCCEEDED], DEBUG, 2));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_tracking_table_still_names_both_scripts_in_order()
 {
    let (outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    assert_eq!(
        filenames,
        [POSTGRES_FIRST_SCRIPT, POSTGRES_SECOND_SCRIPT],
        "the tracking table should name {POSTGRES_FIRST_SCRIPT} and {POSTGRES_SECOND_SCRIPT} in order, and it names {filenames:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_every_tracking_row_keeps_the_stamp_of_the_first_run()
 {
    let (outcome, first_run) = postgres::run_the_migrations_a_second_time().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty()
            && rows
                .iter()
                .all(|row| first_run.started_at <= row.executed_at
                    && row.executed_at <= first_run.ended_at),
        "every tracking row should be stamped during the first run, between {} and {}, and the rows are {rows:#?}",
        first_run.started_at,
        first_run.ended_at
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_table_of_the_first_script_still_exists()
 {
    let (outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    assert!(
        postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            CUSTOMERS
        )
        .await,
        "{CUSTOMERS} should have been created by {POSTGRES_FIRST_SCRIPT}, and it does not exist"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_table_of_the_second_script_still_exists()
 {
    let (outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    assert!(
        postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            DISTRIBUTORS
        )
        .await,
        "{DISTRIBUTORS} should have been created by {POSTGRES_SECOND_SCRIPT}, and it does not exist"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_every_postgres_script_is_in_the_tracking_table_when_migrations_run_then_the_table_of_the_excluded_script_does_not_exist()
 {
    let (outcome, _first_run) = postgres::run_the_migrations_a_second_time().await;
    assert!(
        !postgres::table_exists(&outcome.connection_string, &outcome.database_name, SCHOOLS).await,
        "{SCHOOLS} should not exist because {POSTGRES_EXCLUDED_SCRIPT} was excluded, and it exists"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_cancel_flag_is_set_and_there_is_no_postgres_database_when_migrations_run_then_the_run_succeeds()
 {
    let outcome = postgres::run_the_migrations_with_the_cancel_flag_set().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the cancelled run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_cancel_flag_is_set_and_there_is_no_postgres_database_when_migrations_run_then_the_log_warns_that_the_run_was_cancelled_from_the_outside()
 {
    let _outcome = postgres::run_the_migrations_with_the_cancel_flag_set().await;
    logs_assert(|lines: &[&str]| {
        check_a_log_line_holds(lines, &[CANCELLED_FROM_THE_OUTSIDE], WARN)
    });
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_cancel_flag_is_set_and_there_is_no_postgres_database_when_migrations_run_then_the_database_is_not_created()
 {
    let outcome = postgres::run_the_migrations_with_the_cancel_flag_set().await;
    assert!(
        !postgres::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should not be created, because the run was cancelled before any set-up ran, and it exists"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_failing_postgres_script_when_migrations_run_then_the_run_reports_that_the_migration_process_failed()
 {
    let outcome = postgres::run_the_migrations_with_a_failing_script().await;
    assert_eq!(
        outcome.action.result,
        Err(MIGRATION_FAILED.to_string()),
        "the run should report {MIGRATION_FAILED:?}, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_failing_postgres_script_when_migrations_run_then_the_log_reports_the_failed_migration_process_as_an_error()
 {
    let _outcome = postgres::run_the_migrations_with_a_failing_script().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_FAILED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_failing_postgres_script_when_migrations_run_then_the_log_reports_the_failing_script_as_an_error()
 {
    let _outcome = postgres::run_the_migrations_with_a_failing_script().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPT_FAILED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_failing_postgres_script_when_migrations_run_then_the_log_warns_that_the_later_script_was_skipped()
 {
    let _outcome = postgres::run_the_migrations_with_a_failing_script().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPT_WAS_SKIPPED], WARN));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_failing_postgres_script_when_migrations_run_then_the_tracking_table_names_only_the_good_script()
 {
    let outcome = postgres::run_the_migrations_with_a_failing_script().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    const POSTGRES_GOOD_SCRIPT: &str = "20220101_001_GoodScriptp.sql";
    assert_eq!(
        filenames,
        [POSTGRES_GOOD_SCRIPT],
        "the tracking table should name only {POSTGRES_GOOD_SCRIPT}, and it names {filenames:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_failing_postgres_script_when_migrations_run_then_the_tracking_row_is_stamped_during_the_run()
 {
    let outcome = postgres::run_the_migrations_with_a_failing_script().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty()
            && rows
                .iter()
                .all(|row| outcome.action.started_at <= row.executed_at
                    && row.executed_at <= outcome.action.ended_at),
        "every tracking row should be stamped during the run, between {} and {}, and the rows are {rows:#?}",
        outcome.action.started_at,
        outcome.action.ended_at
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_failing_postgres_script_when_migrations_run_then_the_tracking_row_carries_the_crate_version()
 {
    let outcome = postgres::run_the_migrations_with_a_failing_script().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty() && rows.iter().all(|row| row.version == CRATE_VERSION),
        "every tracking row should carry the crate version {CRATE_VERSION}, and the rows are {rows:#?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_failing_postgres_script_when_migrations_run_then_only_the_tracking_table_and_the_table_of_the_good_script_exist()
 {
    let outcome = postgres::run_the_migrations_with_a_failing_script().await;
    let tables =
        postgres::read_the_tables(&outcome.connection_string, &outcome.database_name).await;
    assert_eq!(
        tables,
        [POSTGRES_TRACKING_TABLE, "good_table"],
        "the tables should be the tracking table and the table of the good script, because the broken script created nothing and the skipped script did not run, and they are {tables:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_does_not_exist_when_migrations_run_then_the_run_reports_that_the_scripts_could_not_be_loaded()
 {
    let outcome = postgres::run_the_migrations_with_a_missing_scripts_directory().await;
    assert_eq!(
        outcome.action.result,
        Err(SCRIPTS_NOT_LOADED.to_string()),
        "the run should report {SCRIPTS_NOT_LOADED:?}, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_does_not_exist_when_migrations_run_then_the_log_reports_that_the_scripts_could_not_be_loaded_as_an_error()
 {
    let _outcome = postgres::run_the_migrations_with_a_missing_scripts_directory().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPTS_NOT_LOADED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_does_not_exist_when_migrations_run_then_the_log_reports_the_failed_migration_process_as_an_error()
 {
    let _outcome = postgres::run_the_migrations_with_a_missing_scripts_directory().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_FAILED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_does_not_exist_when_migrations_run_then_the_log_holds_no_script_that_was_run()
 {
    let _outcome = postgres::run_the_migrations_with_a_missing_scripts_directory().await;
    assert!(
        !logs_contain(SCRIPT_WAS_RUN),
        "the log should not hold {SCRIPT_WAS_RUN:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_does_not_exist_when_migrations_run_then_the_database_exists()
 {
    let outcome = postgres::run_the_migrations_with_a_missing_scripts_directory().await;
    assert!(
        postgres::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should exist, because it is created before the scripts are loaded, and it does not"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_does_not_exist_when_migrations_run_then_only_the_tracking_table_exists()
 {
    let outcome = postgres::run_the_migrations_with_a_missing_scripts_directory().await;
    let tables =
        postgres::read_the_tables(&outcome.connection_string, &outcome.database_name).await;
    assert_eq!(
        tables,
        [POSTGRES_TRACKING_TABLE],
        "the tables should be only the tracking table, because no script ran, and they are {tables:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_does_not_exist_when_migrations_run_then_the_tracking_table_is_empty()
 {
    let outcome = postgres::run_the_migrations_with_a_missing_scripts_directory().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        rows.is_empty(),
        "the tracking table should be empty, and it holds {rows:#?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_the_run_reports_that_the_tracking_table_could_not_be_set_up()
 {
    let outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    assert_eq!(
        outcome.action.result,
        Err(SETUP_TRACKING_TABLE_FAILED.to_string()),
        "the run should report {SETUP_TRACKING_TABLE_FAILED:?}, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_the_log_reports_that_the_tracking_table_could_not_be_set_up_as_an_error()
 {
    let _outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    logs_assert(|lines: &[&str]| {
        check_a_log_line_holds(lines, &[SETUP_TRACKING_TABLE_FAILED], ERROR)
    });
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_the_log_holds_that_the_database_is_set_up()
 {
    let _outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SETUP_DATABASE_SUCCEEDED], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_the_log_reports_the_failed_migration_process_as_an_error()
 {
    let _outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_FAILED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_the_log_holds_no_successful_tracking_table_set_up()
 {
    let _outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    assert!(
        !logs_contain(SETUP_TRACKING_TABLE_SUCCEEDED),
        "the log should not hold {SETUP_TRACKING_TABLE_SUCCEEDED:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_the_log_holds_no_script_that_was_run()
 {
    let _outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    assert!(
        !logs_contain(SCRIPT_WAS_RUN),
        "the log should not hold {SCRIPT_WAS_RUN:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_the_database_still_refuses_connections()
 {
    let outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    assert!(
        !postgres::database_accepts_connections(&outcome.connection_string, &outcome.database_name)
            .await,
        "the database should still refuse connections after the run, and it accepts them"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_the_tracking_table_does_not_exist()
 {
    let outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    postgres::set_the_availability_of_the_database(
        &outcome.connection_string,
        &outcome.database_name,
        DatabaseAvailabilityKind::Online,
    )
    .await;
    assert!(
        !postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            POSTGRES_TRACKING_TABLE
        )
        .await,
        "the tracking table should not exist, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_refuses_connections_when_migrations_run_then_no_table_exists() {
    let outcome = postgres::run_the_migrations_on_a_database_that_refuses_connections().await;
    postgres::set_the_availability_of_the_database(
        &outcome.connection_string,
        &outcome.database_name,
        DatabaseAvailabilityKind::Online,
    )
    .await;
    let tables =
        postgres::read_the_tables(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        tables.is_empty(),
        "no table should exist, because the tracking table was not created and no script ran, and they are {tables:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_delete_runs_then_the_delete_succeeds() {
    let outcome = postgres::delete_a_database_that_does_not_exist().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the delete should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_delete_runs_then_the_log_holds_that_the_delete_has_executed()
 {
    let _outcome = postgres::delete_a_database_that_does_not_exist().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[DELETE_SUCCEEDED], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_delete_runs_then_the_log_holds_no_delete_error() {
    let _outcome = postgres::delete_a_database_that_does_not_exist().await;
    assert!(
        !logs_contain(DELETE_FAILED),
        "the log should not hold {DELETE_FAILED:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_postgres_database_when_delete_runs_then_the_database_still_does_not_exist()
 {
    let outcome = postgres::delete_a_database_that_does_not_exist().await;
    assert!(
        !postgres::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should still not exist after the delete, and it exists"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_with_data_when_migrations_run_then_the_run_succeeds() {
    let outcome = postgres::run_the_migrations_on_a_database_with_data().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run against an existing database should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_with_data_when_migrations_run_then_the_log_holds_that_the_database_is_set_up()
 {
    let _outcome = postgres::run_the_migrations_on_a_database_with_data().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SETUP_DATABASE_SUCCEEDED], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_with_data_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let _outcome = postgres::run_the_migrations_on_a_database_with_data().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_SUCCEEDED], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_with_data_when_migrations_run_then_the_log_holds_no_database_set_up_error()
 {
    let _outcome = postgres::run_the_migrations_on_a_database_with_data().await;
    assert!(
        !logs_contain(SETUP_DATABASE_FAILED),
        "the log should not hold {SETUP_DATABASE_FAILED:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_with_data_when_migrations_run_then_its_data_is_kept() {
    let outcome = postgres::run_the_migrations_on_a_database_with_data().await;
    assert!(
        postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            MARKER_TABLE
        )
        .await,
        "the table that was there before the run should be kept, because the database must not be created again, and it is gone"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_database_with_data_when_migrations_run_then_the_tracking_table_names_all_three_scripts_in_order()
 {
    let outcome = postgres::run_the_migrations_on_a_database_with_data().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    assert_eq!(
        filenames,
        [
            POSTGRES_EXCLUDED_SCRIPT,
            POSTGRES_FIRST_SCRIPT,
            POSTGRES_SECOND_SCRIPT
        ],
        "the tracking table should name {POSTGRES_EXCLUDED_SCRIPT}, {POSTGRES_FIRST_SCRIPT} and {POSTGRES_SECOND_SCRIPT} in order, and it names {filenames:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_connection_string_with_a_database_and_a_query_when_delete_runs_then_the_delete_succeeds()
 {
    let outcome = postgres::delete_with_a_database_and_a_query_in_the_connection_string().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the delete should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_connection_string_with_a_database_and_a_query_when_delete_runs_then_the_database_still_does_not_exist()
 {
    let outcome = postgres::delete_with_a_database_and_a_query_in_the_connection_string().await;
    assert!(
        !postgres::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should still not exist after the delete, and it exists"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_connection_string_with_a_database_and_a_query_when_migrations_run_then_the_run_succeeds()
 {
    let outcome =
        postgres::run_the_migrations_with_a_database_and_a_query_in_the_connection_string().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_connection_string_with_a_database_and_a_query_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let _outcome =
        postgres::run_the_migrations_with_a_database_and_a_query_in_the_connection_string().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_SUCCEEDED], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_connection_string_with_a_database_and_a_query_when_migrations_run_then_the_tracking_table_names_both_scripts_in_order()
 {
    let outcome =
        postgres::run_the_migrations_with_a_database_and_a_query_in_the_connection_string().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    assert_eq!(
        filenames,
        [POSTGRES_FIRST_SCRIPT, POSTGRES_SECOND_SCRIPT],
        "the tracking table should name {POSTGRES_FIRST_SCRIPT} and {POSTGRES_SECOND_SCRIPT} in order, and it names {filenames:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_server_that_does_not_answer_when_delete_runs_then_the_delete_reports_its_failure()
 {
    let report = postgres::delete_on_a_server_that_does_not_answer().await;
    assert_eq!(
        report.result,
        Err(DELETE_FAILED.to_string()),
        "the delete should report {DELETE_FAILED:?}, and it reports {:?}",
        report.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_server_that_does_not_answer_when_delete_runs_then_the_log_reports_the_delete_failure_as_an_error()
 {
    let _report = postgres::delete_on_a_server_that_does_not_answer().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[DELETE_FAILED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_server_that_does_not_answer_when_delete_runs_then_the_log_holds_no_successful_delete()
 {
    let _report = postgres::delete_on_a_server_that_does_not_answer().await;
    assert!(
        !logs_contain(DELETE_SUCCEEDED),
        "the log should not hold {DELETE_SUCCEEDED:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_server_that_does_not_answer_when_migrations_run_then_the_run_reports_that_the_database_could_not_be_set_up()
 {
    let report = postgres::run_the_migrations_on_a_server_that_does_not_answer().await;
    assert_eq!(
        report.result,
        Err(SETUP_DATABASE_FAILED.to_string()),
        "the run should report {SETUP_DATABASE_FAILED:?}, and it reports {:?}",
        report.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_server_that_does_not_answer_when_migrations_run_then_the_log_reports_that_the_database_could_not_be_set_up_as_an_error()
 {
    let _report = postgres::run_the_migrations_on_a_server_that_does_not_answer().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SETUP_DATABASE_FAILED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_server_that_does_not_answer_when_migrations_run_then_the_log_reports_the_failed_migration_process_as_an_error()
 {
    let _report = postgres::run_the_migrations_on_a_server_that_does_not_answer().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_FAILED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_server_that_does_not_answer_when_migrations_run_then_the_log_holds_no_successful_database_set_up()
 {
    let _report = postgres::run_the_migrations_on_a_server_that_does_not_answer().await;
    assert!(
        !logs_contain(SETUP_DATABASE_SUCCEEDED),
        "the log should not hold {SETUP_DATABASE_SUCCEEDED:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_server_that_does_not_answer_when_migrations_run_then_the_log_holds_no_script_that_was_run()
 {
    let _report = postgres::run_the_migrations_on_a_server_that_does_not_answer().await;
    assert!(
        !logs_contain(SCRIPT_WAS_RUN),
        "the log should not hold {SCRIPT_WAS_RUN:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_with_a_folder_when_migrations_run_then_the_run_succeeds()
{
    let outcome = postgres::run_the_migrations_with_a_folder_in_the_scripts_directory().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_with_a_folder_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let _outcome = postgres::run_the_migrations_with_a_folder_in_the_scripts_directory().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_SUCCEEDED], DEBUG));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_with_a_folder_when_migrations_run_then_the_tracking_table_names_only_the_script()
 {
    let outcome = postgres::run_the_migrations_with_a_folder_in_the_scripts_directory().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    const FOLDER_SCRIPT: &str = "20220401_001_FolderScriptp.sql";
    assert_eq!(
        filenames,
        [FOLDER_SCRIPT],
        "the tracking table should name only {FOLDER_SCRIPT}, not the folder, and it names {filenames:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_scripts_directory_with_a_folder_when_migrations_run_then_the_table_of_the_script_exists()
 {
    let outcome = postgres::run_the_migrations_with_a_folder_in_the_scripts_directory().await;
    const FOLDER_TABLE: &str = "folder_table";
    assert!(
        postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            FOLDER_TABLE
        )
        .await,
        "{FOLDER_TABLE} should have been created by the script, and it does not exist"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_postgres_script_when_the_run_is_cancelled_during_it_then_the_run_succeeds()
 {
    let outcome = postgres::cancel_the_run_during_the_slow_first_script().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run cancelled between scripts should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_postgres_script_when_the_run_is_cancelled_during_it_then_the_log_warns_that_the_run_was_cancelled()
 {
    let _outcome = postgres::cancel_the_run_during_the_slow_first_script().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[CANCELLED], WARN));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_postgres_script_when_the_run_is_cancelled_during_it_then_the_log_holds_no_cancel_from_the_outside()
 {
    let _outcome = postgres::cancel_the_run_during_the_slow_first_script().await;
    assert!(
        !logs_contain(CANCELLED_FROM_THE_OUTSIDE),
        "the log should not hold {CANCELLED_FROM_THE_OUTSIDE:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_postgres_script_when_the_run_is_cancelled_during_it_then_the_tracking_table_names_only_the_slow_script()
 {
    let outcome = postgres::cancel_the_run_during_the_slow_first_script().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    const POSTGRES_SLOW_SCRIPT: &str = "20220201_001_SlowScriptp.sql";
    assert_eq!(
        filenames,
        [POSTGRES_SLOW_SCRIPT],
        "the tracking table should name only {POSTGRES_SLOW_SCRIPT}, and it names {filenames:?}"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_postgres_script_when_the_run_is_cancelled_during_it_then_the_table_of_the_slow_script_exists()
 {
    let outcome = postgres::cancel_the_run_during_the_slow_first_script().await;
    assert!(
        postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            SLOW_TABLE
        )
        .await,
        "{SLOW_TABLE} should have been created by the slow script, and it does not exist"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_postgres_script_when_the_run_is_cancelled_during_it_then_the_table_of_the_later_script_does_not_exist()
 {
    let outcome = postgres::cancel_the_run_during_the_slow_first_script().await;
    assert!(
        !postgres::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            LATER_TABLE
        )
        .await,
        "{LATER_TABLE} should not exist, because the run stopped before the later script, and it exists"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_script_that_is_not_utf8_when_migrations_run_then_the_run_reports_that_the_scripts_could_not_be_loaded()
 {
    let outcome = postgres::run_the_migrations_with_a_script_that_is_not_utf8().await;
    assert_eq!(
        outcome.action.result,
        Err(SCRIPTS_NOT_LOADED.to_string()),
        "the run should report {SCRIPTS_NOT_LOADED:?}, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_script_that_is_not_utf8_when_migrations_run_then_the_log_reports_that_the_scripts_could_not_be_loaded_as_an_error()
 {
    let _outcome = postgres::run_the_migrations_with_a_script_that_is_not_utf8().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPTS_NOT_LOADED], ERROR));
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_script_that_is_not_utf8_when_migrations_run_then_the_log_holds_no_script_that_was_run()
 {
    let _outcome = postgres::run_the_migrations_with_a_script_that_is_not_utf8().await;
    assert!(
        !logs_contain(SCRIPT_WAS_RUN),
        "the log should not hold {SCRIPT_WAS_RUN:?}, and it does"
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[traced_test]
async fn given_postgres_script_that_is_not_utf8_when_migrations_run_then_the_tracking_table_is_empty()
 {
    let outcome = postgres::run_the_migrations_with_a_script_that_is_not_utf8().await;
    let rows =
        postgres::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        rows.is_empty(),
        "the tracking table should be empty, and it holds {rows:#?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_run_succeeds() {
    let outcome = mssql::run_the_migrations_on_an_empty_database().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_log_holds_that_the_database_is_set_up()
 {
    let _outcome = mssql::run_the_migrations_on_an_empty_database().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SETUP_DATABASE_SUCCEEDED], DEBUG));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_log_holds_that_the_first_script_was_run()
 {
    let _outcome = mssql::run_the_migrations_on_an_empty_database().await;
    logs_assert(|lines: &[&str]| {
        check_a_log_line_holds(lines, &[SCRIPT_WAS_RUN, MSSQL_FIRST_SCRIPT], DEBUG)
    });
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_log_holds_that_the_second_script_was_run()
 {
    let _outcome = mssql::run_the_migrations_on_an_empty_database().await;
    logs_assert(|lines: &[&str]| {
        check_a_log_line_holds(lines, &[SCRIPT_WAS_RUN, MSSQL_SECOND_SCRIPT], DEBUG)
    });
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let _outcome = mssql::run_the_migrations_on_an_empty_database().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_SUCCEEDED], DEBUG));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_tracking_table_names_both_scripts_in_order()
 {
    let outcome = mssql::run_the_migrations_on_an_empty_database().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    assert_eq!(
        filenames,
        [MSSQL_FIRST_SCRIPT, MSSQL_SECOND_SCRIPT],
        "the tracking table should name {MSSQL_FIRST_SCRIPT} and {MSSQL_SECOND_SCRIPT} in order, and it names {filenames:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_every_tracking_row_is_stamped_during_the_run()
 {
    let outcome = mssql::run_the_migrations_on_an_empty_database().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty()
            && rows
                .iter()
                .all(|row| outcome.action.started_at <= row.executed_at
                    && row.executed_at <= outcome.action.ended_at),
        "every tracking row should be stamped during the run, between {} and {}, and the rows are {rows:#?}",
        outcome.action.started_at,
        outcome.action.ended_at
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_every_tracking_row_carries_the_crate_version()
 {
    let outcome = mssql::run_the_migrations_on_an_empty_database().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty() && rows.iter().all(|row| row.version == CRATE_VERSION),
        "every tracking row should carry the crate version {CRATE_VERSION}, and the rows are {rows:#?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_table_of_the_first_script_exists()
 {
    let outcome = mssql::run_the_migrations_on_an_empty_database().await;
    assert!(
        mssql::table_exists(&outcome.connection_string, &outcome.database_name, BB).await,
        "{BB} should have been created by {MSSQL_FIRST_SCRIPT}, and it does not exist"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_table_of_the_second_script_exists()
 {
    let outcome = mssql::run_the_migrations_on_an_empty_database().await;
    assert!(
        mssql::table_exists(&outcome.connection_string, &outcome.database_name, AA).await,
        "{AA} should have been created by {MSSQL_SECOND_SCRIPT}, and it does not exist"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_migrations_run_then_the_table_of_the_excluded_script_does_not_exist()
 {
    let outcome = mssql::run_the_migrations_on_an_empty_database().await;
    assert!(
        !mssql::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            PLACEHOLDER
        )
        .await,
        "{PLACEHOLDER} should not exist because {MSSQL_EXCLUDED_SCRIPT} was excluded, and it exists"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_run_succeeds()
 {
    let (outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the second run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_log_holds_that_the_database_is_set_up()
 {
    let (_outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    logs_assert(|lines: &[&str]| {
        check_log_lines_hold(lines, &[SETUP_DATABASE_SUCCEEDED], DEBUG, 2)
    });
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_log_holds_that_the_tracking_table_is_set_up()
 {
    let (_outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    logs_assert(|lines: &[&str]| {
        check_log_lines_hold(lines, &[SETUP_TRACKING_TABLE_SUCCEEDED], DEBUG, 2)
    });
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_log_holds_that_the_scripts_were_already_run()
 {
    let (_outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPT_WAS_ALREADY_RUN], DEBUG));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let (_outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    logs_assert(|lines: &[&str]| check_log_lines_hold(lines, &[MIGRATION_SUCCEEDED], DEBUG, 2));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_tracking_table_still_names_both_scripts_in_order()
 {
    let (outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    assert_eq!(
        filenames,
        [MSSQL_FIRST_SCRIPT, MSSQL_SECOND_SCRIPT],
        "the tracking table should name {MSSQL_FIRST_SCRIPT} and {MSSQL_SECOND_SCRIPT} in order, and it names {filenames:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_every_tracking_row_keeps_the_stamp_of_the_first_run()
 {
    let (outcome, first_run) = mssql::run_the_migrations_a_second_time().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty()
            && rows
                .iter()
                .all(|row| first_run.started_at <= row.executed_at
                    && row.executed_at <= first_run.ended_at),
        "every tracking row should be stamped during the first run, between {} and {}, and the rows are {rows:#?}",
        first_run.started_at,
        first_run.ended_at
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_table_of_the_first_script_still_exists()
 {
    let (outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    assert!(
        mssql::table_exists(&outcome.connection_string, &outcome.database_name, BB).await,
        "{BB} should have been created by {MSSQL_FIRST_SCRIPT}, and it does not exist"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_table_of_the_second_script_still_exists()
 {
    let (outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    assert!(
        mssql::table_exists(&outcome.connection_string, &outcome.database_name, AA).await,
        "{AA} should have been created by {MSSQL_SECOND_SCRIPT}, and it does not exist"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_every_mssql_script_is_in_the_tracking_table_when_migrations_run_then_the_table_of_the_excluded_script_does_not_exist()
 {
    let (outcome, _first_run) = mssql::run_the_migrations_a_second_time().await;
    assert!(
        !mssql::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            PLACEHOLDER
        )
        .await,
        "{PLACEHOLDER} should not exist because {MSSQL_EXCLUDED_SCRIPT} was excluded, and it exists"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_cancel_flag_is_set_and_there_is_no_mssql_database_when_migrations_run_then_the_run_succeeds()
 {
    let outcome = mssql::run_the_migrations_with_the_cancel_flag_set().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the cancelled run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_cancel_flag_is_set_and_there_is_no_mssql_database_when_migrations_run_then_the_log_warns_that_the_run_was_cancelled_from_the_outside()
 {
    let _outcome = mssql::run_the_migrations_with_the_cancel_flag_set().await;
    logs_assert(|lines: &[&str]| {
        check_a_log_line_holds(lines, &[CANCELLED_FROM_THE_OUTSIDE], WARN)
    });
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_cancel_flag_is_set_and_there_is_no_mssql_database_when_migrations_run_then_the_database_is_not_created()
 {
    let outcome = mssql::run_the_migrations_with_the_cancel_flag_set().await;
    assert!(
        !mssql::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should not be created, because the run was cancelled before any set-up ran, and it exists"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_failing_mssql_script_when_migrations_run_then_the_run_reports_that_the_migration_process_failed()
 {
    let outcome = mssql::run_the_migrations_with_a_failing_script().await;
    assert_eq!(
        outcome.action.result,
        Err(MIGRATION_FAILED.to_string()),
        "the run should report {MIGRATION_FAILED:?}, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_failing_mssql_script_when_migrations_run_then_the_log_reports_the_failed_migration_process_as_an_error()
 {
    let _outcome = mssql::run_the_migrations_with_a_failing_script().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_FAILED], ERROR));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_failing_mssql_script_when_migrations_run_then_the_log_reports_the_failing_script_as_an_error()
 {
    let _outcome = mssql::run_the_migrations_with_a_failing_script().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPT_FAILED], ERROR));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_failing_mssql_script_when_migrations_run_then_the_log_warns_that_the_later_script_was_skipped()
 {
    let _outcome = mssql::run_the_migrations_with_a_failing_script().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPT_WAS_SKIPPED], WARN));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_failing_mssql_script_when_migrations_run_then_the_tracking_table_names_only_the_good_script()
 {
    let outcome = mssql::run_the_migrations_with_a_failing_script().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    const MSSQL_GOOD_SCRIPT: &str = "20220101_001_GoodScript.sql";
    assert_eq!(
        filenames,
        [MSSQL_GOOD_SCRIPT],
        "the tracking table should name only {MSSQL_GOOD_SCRIPT}, and it names {filenames:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_failing_mssql_script_when_migrations_run_then_the_tracking_row_is_stamped_during_the_run()
 {
    let outcome = mssql::run_the_migrations_with_a_failing_script().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty()
            && rows
                .iter()
                .all(|row| outcome.action.started_at <= row.executed_at
                    && row.executed_at <= outcome.action.ended_at),
        "every tracking row should be stamped during the run, between {} and {}, and the rows are {rows:#?}",
        outcome.action.started_at,
        outcome.action.ended_at
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_failing_mssql_script_when_migrations_run_then_the_tracking_row_carries_the_crate_version()
 {
    let outcome = mssql::run_the_migrations_with_a_failing_script().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        !rows.is_empty() && rows.iter().all(|row| row.version == CRATE_VERSION),
        "every tracking row should carry the crate version {CRATE_VERSION}, and the rows are {rows:#?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_failing_mssql_script_when_migrations_run_then_only_the_tracking_table_and_the_table_of_the_good_script_exist()
 {
    let outcome = mssql::run_the_migrations_with_a_failing_script().await;
    let tables = mssql::read_the_tables(&outcome.connection_string, &outcome.database_name).await;
    assert_eq!(
        tables,
        [MSSQL_TRACKING_TABLE, "goodtable"],
        "the tables should be the tracking table and the table of the good script, because the broken script created nothing and the skipped script did not run, and they are {tables:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_scripts_directory_does_not_exist_when_migrations_run_then_the_run_reports_that_the_scripts_could_not_be_loaded()
 {
    let outcome = mssql::run_the_migrations_with_a_missing_scripts_directory().await;
    assert_eq!(
        outcome.action.result,
        Err(SCRIPTS_NOT_LOADED.to_string()),
        "the run should report {SCRIPTS_NOT_LOADED:?}, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_scripts_directory_does_not_exist_when_migrations_run_then_the_log_reports_that_the_scripts_could_not_be_loaded_as_an_error()
 {
    let _outcome = mssql::run_the_migrations_with_a_missing_scripts_directory().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SCRIPTS_NOT_LOADED], ERROR));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_scripts_directory_does_not_exist_when_migrations_run_then_the_log_reports_the_failed_migration_process_as_an_error()
 {
    let _outcome = mssql::run_the_migrations_with_a_missing_scripts_directory().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_FAILED], ERROR));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_scripts_directory_does_not_exist_when_migrations_run_then_the_log_holds_no_script_that_was_run()
 {
    let _outcome = mssql::run_the_migrations_with_a_missing_scripts_directory().await;
    assert!(
        !logs_contain(SCRIPT_WAS_RUN),
        "the log should not hold {SCRIPT_WAS_RUN:?}, and it does"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_scripts_directory_does_not_exist_when_migrations_run_then_the_database_exists()
{
    let outcome = mssql::run_the_migrations_with_a_missing_scripts_directory().await;
    assert!(
        mssql::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should exist, because it is created before the scripts are loaded, and it does not"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_scripts_directory_does_not_exist_when_migrations_run_then_only_the_tracking_table_exists()
 {
    let outcome = mssql::run_the_migrations_with_a_missing_scripts_directory().await;
    let tables = mssql::read_the_tables(&outcome.connection_string, &outcome.database_name).await;
    assert_eq!(
        tables,
        [MSSQL_TRACKING_TABLE],
        "the tables should be only the tracking table, because no script ran, and they are {tables:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_scripts_directory_does_not_exist_when_migrations_run_then_the_tracking_table_is_empty()
 {
    let outcome = mssql::run_the_migrations_with_a_missing_scripts_directory().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        rows.is_empty(),
        "the tracking table should be empty, and it holds {rows:#?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_the_run_reports_that_the_tracking_table_could_not_be_set_up()
 {
    let outcome = mssql::run_the_migrations_on_an_offline_database().await;
    assert_eq!(
        outcome.action.result,
        Err(SETUP_TRACKING_TABLE_FAILED.to_string()),
        "the run should report {SETUP_TRACKING_TABLE_FAILED:?}, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_the_log_reports_that_the_tracking_table_could_not_be_set_up_as_an_error()
 {
    let _outcome = mssql::run_the_migrations_on_an_offline_database().await;
    logs_assert(|lines: &[&str]| {
        check_a_log_line_holds(lines, &[SETUP_TRACKING_TABLE_FAILED], ERROR)
    });
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_the_log_holds_that_the_database_is_set_up()
 {
    let _outcome = mssql::run_the_migrations_on_an_offline_database().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SETUP_DATABASE_SUCCEEDED], DEBUG));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_the_log_reports_the_failed_migration_process_as_an_error()
 {
    let _outcome = mssql::run_the_migrations_on_an_offline_database().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_FAILED], ERROR));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_the_log_holds_no_successful_tracking_table_set_up()
 {
    let _outcome = mssql::run_the_migrations_on_an_offline_database().await;
    assert!(
        !logs_contain(SETUP_TRACKING_TABLE_SUCCEEDED),
        "the log should not hold {SETUP_TRACKING_TABLE_SUCCEEDED:?}, and it does"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_the_log_holds_no_script_that_was_run()
 {
    let _outcome = mssql::run_the_migrations_on_an_offline_database().await;
    assert!(
        !logs_contain(SCRIPT_WAS_RUN),
        "the log should not hold {SCRIPT_WAS_RUN:?}, and it does"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_the_database_is_still_offline() {
    let outcome = mssql::run_the_migrations_on_an_offline_database().await;
    assert!(
        !mssql::database_is_online(&outcome.connection_string, &outcome.database_name).await,
        "the database should still be offline after the run, and it is online"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_the_tracking_table_does_not_exist()
 {
    let outcome = mssql::run_the_migrations_on_an_offline_database().await;
    mssql::set_the_availability_of_the_database(
        &outcome.connection_string,
        &outcome.database_name,
        DatabaseAvailabilityKind::Online,
    )
    .await;
    assert!(
        !mssql::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            MSSQL_TRACKING_TABLE
        )
        .await,
        "the tracking table should not exist, and it does"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_is_offline_when_migrations_run_then_no_table_exists() {
    let outcome = mssql::run_the_migrations_on_an_offline_database().await;
    mssql::set_the_availability_of_the_database(
        &outcome.connection_string,
        &outcome.database_name,
        DatabaseAvailabilityKind::Online,
    )
    .await;
    let tables = mssql::read_the_tables(&outcome.connection_string, &outcome.database_name).await;
    assert!(
        tables.is_empty(),
        "no table should exist, because the tracking table was not created and no script ran, and they are {tables:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_delete_runs_then_the_delete_succeeds() {
    let outcome = mssql::delete_a_database_that_does_not_exist().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the delete should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_delete_runs_then_the_log_holds_that_the_delete_has_executed()
 {
    let _outcome = mssql::delete_a_database_that_does_not_exist().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[DELETE_SUCCEEDED], DEBUG));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_delete_runs_then_the_log_holds_no_delete_error() {
    let _outcome = mssql::delete_a_database_that_does_not_exist().await;
    assert!(
        !logs_contain(DELETE_FAILED),
        "the log should not hold {DELETE_FAILED:?}, and it does"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_when_delete_runs_then_the_database_still_does_not_exist()
{
    let outcome = mssql::delete_a_database_that_does_not_exist().await;
    assert!(
        !mssql::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should still not exist after the delete, and it exists"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_with_data_when_migrations_run_then_the_run_succeeds() {
    let outcome = mssql::run_the_migrations_on_a_database_with_data().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run against an existing database should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_with_data_when_migrations_run_then_the_log_holds_that_the_database_is_set_up()
 {
    let _outcome = mssql::run_the_migrations_on_a_database_with_data().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[SETUP_DATABASE_SUCCEEDED], DEBUG));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_with_data_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let _outcome = mssql::run_the_migrations_on_a_database_with_data().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_SUCCEEDED], DEBUG));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_with_data_when_migrations_run_then_the_log_holds_no_database_set_up_error()
 {
    let _outcome = mssql::run_the_migrations_on_a_database_with_data().await;
    assert!(
        !logs_contain(SETUP_DATABASE_FAILED),
        "the log should not hold {SETUP_DATABASE_FAILED:?}, and it does"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_with_data_when_migrations_run_then_its_data_is_kept() {
    let outcome = mssql::run_the_migrations_on_a_database_with_data().await;
    assert!(
        mssql::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            MARKER_TABLE
        )
        .await,
        "the table that was there before the run should be kept, because the database must not be created again, and it is gone"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_mssql_database_with_data_when_migrations_run_then_the_tracking_table_names_all_three_scripts_in_order()
 {
    let outcome = mssql::run_the_migrations_on_a_database_with_data().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    assert_eq!(
        filenames,
        [
            MSSQL_EXCLUDED_SCRIPT,
            MSSQL_FIRST_SCRIPT,
            MSSQL_SECOND_SCRIPT
        ],
        "the tracking table should name {MSSQL_EXCLUDED_SCRIPT}, {MSSQL_FIRST_SCRIPT} and {MSSQL_SECOND_SCRIPT} in order, and it names {filenames:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_with_a_quote_and_a_bracket_in_its_name_when_delete_runs_then_the_delete_succeeds()
 {
    let outcome = mssql::delete_a_database_with_a_quote_and_a_bracket_that_does_not_exist().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the delete should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_with_a_quote_and_a_bracket_in_its_name_when_delete_runs_then_the_database_still_does_not_exist()
 {
    let outcome = mssql::delete_a_database_with_a_quote_and_a_bracket_that_does_not_exist().await;
    assert!(
        !mssql::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should still not exist after the delete, and it exists"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_with_a_quote_and_a_bracket_in_its_name_when_migrations_run_then_the_run_succeeds()
 {
    let outcome = mssql::run_the_migrations_on_a_database_with_a_quote_and_a_bracket().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_with_a_quote_and_a_bracket_in_its_name_when_migrations_run_then_the_log_holds_that_the_migration_process_succeeded()
 {
    let _outcome = mssql::run_the_migrations_on_a_database_with_a_quote_and_a_bracket().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[MIGRATION_SUCCEEDED], DEBUG));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_with_a_quote_and_a_bracket_in_its_name_when_migrations_run_then_the_database_is_created()
 {
    let outcome = mssql::run_the_migrations_on_a_database_with_a_quote_and_a_bracket().await;
    assert!(
        mssql::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the run should create the database, and it does not exist"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_no_mssql_database_with_a_quote_and_a_bracket_in_its_name_when_migrations_run_then_the_tracking_table_names_both_scripts_in_order()
 {
    let outcome = mssql::run_the_migrations_on_a_database_with_a_quote_and_a_bracket().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    assert_eq!(
        filenames,
        [MSSQL_FIRST_SCRIPT, MSSQL_SECOND_SCRIPT],
        "the tracking table should name {MSSQL_FIRST_SCRIPT} and {MSSQL_SECOND_SCRIPT} in order, and it names {filenames:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_an_mssql_database_with_a_quote_and_a_bracket_in_its_name_when_delete_runs_then_the_delete_succeeds()
 {
    let outcome = mssql::delete_a_migrated_database_with_a_quote_and_a_bracket().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the delete should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_there_is_an_mssql_database_with_a_quote_and_a_bracket_in_its_name_when_delete_runs_then_the_database_no_longer_exists()
 {
    let outcome = mssql::delete_a_migrated_database_with_a_quote_and_a_bracket().await;
    assert!(
        !mssql::database_exists(&outcome.connection_string, &outcome.database_name).await,
        "the database should be gone after the delete, and it exists"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_mssql_script_when_the_run_is_cancelled_during_it_then_the_run_succeeds() {
    let outcome = mssql::cancel_the_run_during_the_slow_first_script().await;
    assert_eq!(
        outcome.action.result,
        Ok(()),
        "the run cancelled between scripts should succeed, and it reports {:?}",
        outcome.action.result
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_mssql_script_when_the_run_is_cancelled_during_it_then_the_log_warns_that_the_run_was_cancelled()
 {
    let _outcome = mssql::cancel_the_run_during_the_slow_first_script().await;
    logs_assert(|lines: &[&str]| check_a_log_line_holds(lines, &[CANCELLED], WARN));
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_mssql_script_when_the_run_is_cancelled_during_it_then_the_log_holds_no_cancel_from_the_outside()
 {
    let _outcome = mssql::cancel_the_run_during_the_slow_first_script().await;
    assert!(
        !logs_contain(CANCELLED_FROM_THE_OUTSIDE),
        "the log should not hold {CANCELLED_FROM_THE_OUTSIDE:?}, and it does"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_mssql_script_when_the_run_is_cancelled_during_it_then_the_tracking_table_names_only_the_slow_script()
 {
    let outcome = mssql::cancel_the_run_during_the_slow_first_script().await;
    let rows =
        mssql::read_the_tracking_rows(&outcome.connection_string, &outcome.database_name).await;
    let filenames = filenames_of(&rows);
    const MSSQL_SLOW_SCRIPT: &str = "20220201_001_SlowScript.sql";
    assert_eq!(
        filenames,
        [MSSQL_SLOW_SCRIPT],
        "the tracking table should name only {MSSQL_SLOW_SCRIPT}, and it names {filenames:?}"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_mssql_script_when_the_run_is_cancelled_during_it_then_the_table_of_the_slow_script_exists()
 {
    let outcome = mssql::cancel_the_run_during_the_slow_first_script().await;
    assert!(
        mssql::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            SLOW_TABLE
        )
        .await,
        "{SLOW_TABLE} should have been created by the slow script, and it does not exist"
    );
}

#[cfg(feature = "mssql")]
#[tokio::test]
#[traced_test]
async fn given_slow_first_mssql_script_when_the_run_is_cancelled_during_it_then_the_table_of_the_later_script_does_not_exist()
 {
    let outcome = mssql::cancel_the_run_during_the_slow_first_script().await;
    assert!(
        !mssql::table_exists(
            &outcome.connection_string,
            &outcome.database_name,
            LATER_TABLE
        )
        .await,
        "{LATER_TABLE} should not exist, because the run stopped before the later script, and it exists"
    );
}
