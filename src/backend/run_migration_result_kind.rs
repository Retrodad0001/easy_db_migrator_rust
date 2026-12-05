/// What happened to one migration script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunMigrationResultKind {
    /// The script ran and was added to the tracking table.
    MigrationScriptExecuted,
    /// The script is already in the tracking table, so it did not run again.
    ScriptSkippedBecauseAlreadyRun,
    /// The cancel flag was set before the script ran.
    MigrationWasCancelled,
}
