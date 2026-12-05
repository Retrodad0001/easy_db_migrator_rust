use time::{Date, Month};

use crate::error_kind::ErrorKind;

/// A migration script, named `yyyyMMdd_NNN_name.sql`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Script {
    /// The filename of the script.
    pub(crate) filename: String,
    /// The SQL the script runs.
    pub(crate) content: String,
    /// The date at the start of the filename (`yyyyMMdd`).
    pub(crate) date_part: Date,
    /// The sequence number after the date (`NNN`), which orders scripts of the same day.
    pub(crate) sequence_part: u32,
}

impl Script {
    /// Checks the filename and content of a script and reads the date and sequence number from the filename.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorKind::InvalidScriptName`] when the filename or the content is empty, or when the filename does not match `yyyyMMdd_NNN_name.sql` with a real date.
    pub(crate) fn new(filename: String, content: String) -> Result<Self, ErrorKind> {
        if filename.trim().is_empty() {
            return Err(ErrorKind::InvalidScriptName {
                filename,
                reason: "filename cannot be empty".to_string(),
            });
        }

        if content.trim().is_empty() {
            return Err(ErrorKind::InvalidScriptName {
                filename,
                reason: "content cannot be empty".to_string(),
            });
        }

        let Some(prefix) = filename.as_bytes().get(..12) else {
            return Err(ErrorKind::InvalidScriptName {
                filename,
                reason: "expected 'yyyyMMdd_NNN_name.sql'".to_string(),
            });
        };
        if !prefix.is_ascii() {
            return Err(ErrorKind::InvalidScriptName {
                filename,
                reason: "expected 'yyyyMMdd_NNN_name.sql'".to_string(),
            });
        }

        let Some(&separator) = prefix.get(8) else {
            return Err(ErrorKind::InvalidScriptName {
                filename,
                reason: "expected 'yyyyMMdd_NNN_name.sql'".to_string(),
            });
        };
        if separator != b'_' {
            return Err(ErrorKind::InvalidScriptName {
                filename,
                reason: "expected '_' separator after the date part".to_string(),
            });
        }

        let year: i32 = filename[0..4]
            .parse()
            .map_err(|error| ErrorKind::InvalidScriptName {
                filename: filename.clone(),
                reason: format!("expected a 4-digit year at position 0: {error}"),
            })?;
        let month: u8 = filename[4..6]
            .parse()
            .map_err(|error| ErrorKind::InvalidScriptName {
                filename: filename.clone(),
                reason: format!("expected a 2-digit month at position 4: {error}"),
            })?;
        let day: u8 = filename[6..8]
            .parse()
            .map_err(|error| ErrorKind::InvalidScriptName {
                filename: filename.clone(),
                reason: format!("expected a 2-digit day at position 6: {error}"),
            })?;
        let date_part = Month::try_from(month)
            .and_then(|month| Date::from_calendar_date(year, month, day))
            .ok()
            .ok_or_else(|| ErrorKind::InvalidScriptName {
                filename: filename.clone(),
                reason: "date part is not a valid calendar date".to_string(),
            })?;

        let sequence_part: u32 =
            filename[9..12]
                .parse()
                .map_err(|error| ErrorKind::InvalidScriptName {
                    filename: filename.clone(),
                    reason: format!("expected a 3-digit sequence number at position 9: {error}"),
                })?;

        Ok(Self {
            filename,
            content,
            date_part,
            sequence_part,
        })
    }
}

#[cfg(test)]
mod tests {
    use time::Month;

    use super::Script;
    use crate::error_kind::ErrorKind;

    const CONTENT: &str = "CREATE TABLE customers (id INTEGER PRIMARY KEY);";
    const NAME_PATTERN: &str = "expected 'yyyyMMdd_NNN_name.sql'";
    const NOT_A_DATE: &str = "date part is not a valid calendar date";

    fn new_script(filename: &str) -> Result<Script, ErrorKind> {
        Script::new(filename.to_string(), CONTENT.to_string())
    }

    #[must_use]
    fn reason_of(result: Result<Script, ErrorKind>) -> Option<String> {
        let Err(ErrorKind::InvalidScriptName { reason, .. }) = result else {
            return None;
        };
        Some(reason)
    }

    #[must_use]
    fn date_and_sequence_of(result: Result<Script, ErrorKind>) -> Option<(i32, Month, u8, u32)> {
        let Ok(script) = result else {
            return None;
        };
        let (year, month, day) = script.date_part.to_calendar_date();
        Some((year, month, day, script.sequence_part))
    }

    #[test]
    fn given_valid_name_when_script_is_created_then_date_and_sequence_are_read() {
        assert_eq!(
            date_and_sequence_of(new_script("20211230_002_Script2p.sql")),
            Some((2021, Month::December, 30, 2)),
            "the date and the sequence should be read from the name, and they are not"
        );
    }

    #[test]
    fn given_leap_day_in_a_leap_year_when_script_is_created_then_it_is_accepted() {
        assert_eq!(
            date_and_sequence_of(new_script("20240229_001_leap.sql")),
            Some((2024, Month::February, 29, 1)),
            "29 February 2024 should be accepted, and it is not"
        );
    }

    #[test]
    fn given_leap_day_in_a_common_year_when_script_is_created_then_it_is_refused() {
        assert_eq!(
            reason_of(new_script("20230229_001_leap.sql")).as_deref(),
            Some(NOT_A_DATE),
            "29 February 2023 should be refused as no calendar date, and it is not"
        );
    }

    #[test]
    fn given_month_00_when_script_is_created_then_it_is_refused() {
        assert_eq!(
            reason_of(new_script("20210030_001_x.sql")).as_deref(),
            Some(NOT_A_DATE),
            "month 00 should be refused as no calendar date, and it is not"
        );
    }

    #[test]
    fn given_month_13_when_script_is_created_then_it_is_refused() {
        assert_eq!(
            reason_of(new_script("20211330_001_x.sql")).as_deref(),
            Some(NOT_A_DATE),
            "month 13 should be refused as no calendar date, and it is not"
        );
    }

    #[test]
    fn given_day_00_when_script_is_created_then_it_is_refused() {
        assert_eq!(
            reason_of(new_script("20211200_001_x.sql")).as_deref(),
            Some(NOT_A_DATE),
            "day 00 should be refused as no calendar date, and it is not"
        );
    }

    #[test]
    fn given_30_february_when_script_is_created_then_it_is_refused() {
        assert_eq!(
            reason_of(new_script("20210230_001_x.sql")).as_deref(),
            Some(NOT_A_DATE),
            "30 February should be refused as no calendar date, and it is not"
        );
    }

    #[test]
    fn given_blank_filename_when_script_is_created_then_it_is_refused() {
        assert_eq!(
            reason_of(new_script("  ")).as_deref(),
            Some("filename cannot be empty"),
            "a blank filename should be refused, and it is not"
        );
    }

    #[test]
    fn given_blank_content_when_script_is_created_then_it_is_refused() {
        assert_eq!(
            reason_of(Script::new(
                "20211230_002_Script2p.sql".to_string(),
                " \n ".to_string()
            ))
            .as_deref(),
            Some("content cannot be empty"),
            "blank content should be refused, and it is not"
        );
    }

    #[test]
    fn given_name_shorter_than_its_prefix_when_script_is_created_then_the_pattern_is_named() {
        assert_eq!(
            reason_of(new_script("20211230_01")).as_deref(),
            Some(NAME_PATTERN),
            "a name shorter than its prefix should be refused with the name pattern, and it is not"
        );
    }

    #[test]
    fn given_non_ascii_prefix_when_script_is_created_then_the_pattern_is_named() {
        assert_eq!(
            reason_of(new_script("2021123\u{e9}_001_x.sql")).as_deref(),
            Some(NAME_PATTERN),
            "a prefix with a non-ASCII character should be refused with the name pattern, and it is not"
        );
    }

    #[test]
    fn given_wrong_separator_when_script_is_created_then_it_is_refused() {
        assert_eq!(
            reason_of(new_script("20211230-002_Script2p.sql")).as_deref(),
            Some("expected '_' separator after the date part"),
            "a wrong separator should be refused, and it is not"
        );
    }

    #[test]
    fn given_letter_in_the_year_when_script_is_created_then_the_year_is_named() {
        const EXPECTED_START: &str = "expected a 4-digit year at position 0";
        let reason = reason_of(new_script("2o21l230_002_x.sql"));
        assert!(
            reason
                .as_deref()
                .is_some_and(|reason| reason.starts_with(EXPECTED_START)),
            "a letter in the year should be refused with '{EXPECTED_START}', and it is refused with {reason:?}"
        );
    }

    #[test]
    fn given_letter_in_the_month_when_script_is_created_then_the_month_is_named() {
        const EXPECTED_START: &str = "expected a 2-digit month at position 4";
        let reason = reason_of(new_script("2021x230_002_x.sql"));
        assert!(
            reason
                .as_deref()
                .is_some_and(|reason| reason.starts_with(EXPECTED_START)),
            "a letter in the month should be refused with '{EXPECTED_START}', and it is refused with {reason:?}"
        );
    }

    #[test]
    fn given_letter_in_the_day_when_script_is_created_then_the_day_is_named() {
        const EXPECTED_START: &str = "expected a 2-digit day at position 6";
        let reason = reason_of(new_script("202112x0_002_x.sql"));
        assert!(
            reason
                .as_deref()
                .is_some_and(|reason| reason.starts_with(EXPECTED_START)),
            "a letter in the day should be refused with '{EXPECTED_START}', and it is refused with {reason:?}"
        );
    }

    #[test]
    fn given_letter_in_the_sequence_number_when_script_is_created_then_the_sequence_number_is_named()
     {
        const EXPECTED_START: &str = "expected a 3-digit sequence number at position 9";
        let reason = reason_of(new_script("20211230_0x2_x.sql"));
        assert!(
            reason
                .as_deref()
                .is_some_and(|reason| reason.starts_with(EXPECTED_START)),
            "a letter in the sequence number should be refused with '{EXPECTED_START}', and it is refused with {reason:?}"
        );
    }
}
