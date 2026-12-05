/// How a run of the migration scripts ended.
pub(crate) enum RunOutcomeKind {
    /// Every script ran or was already in the tracking table.
    Succeeded,
    /// A script failed, so the scripts after it did not run.
    Failed,
    /// The cancel flag was set, so the run stopped before the next script.
    Cancelled,
}
