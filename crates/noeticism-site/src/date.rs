//! Days and times in words, from a Unix timestamp, with no clock and no library.
//!
//! A page that says "three minutes ago" is wrong the moment it is published. So
//! pages give the day, in a form a person reads and a machine parses.

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `2026-12-14T01:02:03Z`
pub fn stamp(secs: u64) -> String {
    let (days, clock) = (secs / 86_400, secs % 86_400);
    let (year, month, day) = civil(days as i64);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        clock / 3_600,
        clock / 60 % 60,
        clock % 60
    )
}

/// `Dec 14, 2026`
pub fn words(secs: u64) -> String {
    let (year, month, day) = civil((secs / 86_400) as i64);
    format!("{} {day}, {year}", MONTHS[(month - 1) as usize])
}

/// The year, month, and day of a count of days since 1970-01-01.
fn civil(days: i64) -> (i64, u32, u32) {
    // Howard Hinnant's algorithm, shifted so the era starts on 0000-03-01.
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = (shifted - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_pattern = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_pattern + 2) / 5 + 1) as u32;
    let month = if month_pattern < 10 {
        month_pattern + 3
    } else {
        month_pattern - 9
    } as u32;
    let year = year_of_era as i64 + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_moments_read_as_expected() {
        for (secs, stamp_text, words_text) in [
            (0, "1970-01-01T00:00:00Z", "Jan 1, 1970"),
            (946_684_800, "2000-01-01T00:00:00Z", "Jan 1, 2000"),
            (951_782_400, "2000-02-29T00:00:00Z", "Feb 29, 2000"),
            (1_709_164_800, "2024-02-29T00:00:00Z", "Feb 29, 2024"),
            (1_767_225_600, "2026-01-01T00:00:00Z", "Jan 1, 2026"),
            (1_797_204_123, "2026-12-13T23:22:03Z", "Dec 13, 2026"),
            (1_798_156_800, "2026-12-25T00:00:00Z", "Dec 25, 2026"),
            (4_102_444_800, "2100-01-01T00:00:00Z", "Jan 1, 2100"),
        ] {
            assert_eq!(stamp(secs), stamp_text);
            assert_eq!(words(secs), words_text);
        }
    }
}
