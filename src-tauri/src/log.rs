//! The session log.
//!
//! CSV is the storage, not an export format. One append-only file per calendar
//! month means "this month's report" is simply this month's file, with no
//! export step to run and nowhere for the data to drift out of sync.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local, SecondsFormat};

use crate::timer::FinishedPeriod;

pub const HEADER: [&str; 7] = [
    "started_at",
    "ended_at",
    "kind",
    "name",
    "status",
    "duration_seconds",
    "paused_seconds",
];

/// Monthly files are chosen by the period's *start* time, so that a file for a
/// past month can never gain new rows and is final the moment the month ends.
pub fn file_name_for(started_at: DateTime<Local>) -> String {
    format!("sessions-{:04}-{:02}.csv", started_at.year(), started_at.month())
}

pub fn path_for(dir: &Path, started_at: DateTime<Local>) -> PathBuf {
    dir.join(file_name_for(started_at))
}

fn row(period: &FinishedPeriod) -> [String; 7] {
    [
        period
            .started_at
            .to_rfc3339_opts(SecondsFormat::Secs, false),
        period.ended_at.to_rfc3339_opts(SecondsFormat::Secs, false),
        period.kind.as_str().to_string(),
        period.name.clone(),
        period.status.as_str().to_string(),
        period.duration.as_secs().to_string(),
        period.paused().as_secs().to_string(),
    ]
}

/// Appends one row and syncs it to disk.
///
/// `sync_all` rather than `flush`: flush survives the process being killed but
/// not power loss, and at a few rows an hour the cost is irrelevant. The file
/// is not held open between calls, so the user is free to move or edit it.
pub fn append(dir: &Path, period: &FinishedPeriod) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = path_for(dir, period.started_at);
    let is_new = !path.exists();

    let file: File = OpenOptions::new().create(true).append(true).open(&path)?;
    let mut w = csv::WriterBuilder::new()
        .has_headers(false)
        .from_writer(file);

    if is_new {
        w.write_record(HEADER)?;
    }
    w.write_record(row(period))?;
    w.flush()?;

    let file = w.into_inner().map_err(|e| io::Error::other(e.to_string()))?;
    file.sync_all()?;
    Ok(path)
}

/// The current month's file, if it exists. Never creates one - asking to read
/// the log must not be what brings it into being.
pub fn current_month_path(dir: &Path, now: DateTime<Local>) -> Option<PathBuf> {
    let p = path_for(dir, now);
    p.exists().then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::{PeriodKind, Status};
    use chrono::TimeZone;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir().join(format!(
                "pomodoro-test-{}-{}",
                std::process::id(),
                n
            ));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn at(y: i32, m: u32, d: u32, h: u32, mi: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(y, m, d, h, mi, 0).single().unwrap()
    }

    fn period(name: &str, start: DateTime<Local>, end: DateTime<Local>, dur: u64) -> FinishedPeriod {
        FinishedPeriod {
            kind: PeriodKind::Work,
            name: name.to_string(),
            started_at: start,
            ended_at: end,
            status: Status::Completed,
            duration: Duration::from_secs(dur),
        }
    }

    fn read(path: &Path) -> Vec<Vec<String>> {
        let text = fs::read_to_string(path).unwrap();
        csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(text.as_bytes())
            .records()
            .map(|r| r.unwrap().iter().map(|s| s.to_string()).collect())
            .collect()
    }

    #[test]
    fn new_file_gets_exactly_one_header() {
        let d = TempDir::new();
        let p = period("Work", at(2026, 3, 15, 9, 0), at(2026, 3, 15, 9, 25), 1500);
        let path = append(d.path(), &p).unwrap();
        append(d.path(), &p).unwrap();
        append(d.path(), &p).unwrap();

        let rows = read(&path);
        assert_eq!(rows[0], HEADER.to_vec());
        assert_eq!(rows.len(), 4, "one header plus three data rows");
        assert!(rows[1..].iter().all(|r| r[0] != "started_at"));
    }

    #[test]
    fn header_names_seven_columns() {
        let d = TempDir::new();
        let p = period("Work", at(2026, 3, 15, 9, 0), at(2026, 3, 15, 9, 25), 1500);
        let path = append(d.path(), &p).unwrap();
        assert_eq!(read(&path)[0].len(), 7);
    }

    #[test]
    fn names_with_commas_and_quotes_round_trip() {
        let d = TempDir::new();
        for name in [
            "Write specs, then review",
            r#"Fix the "urgent" bug"#,
            "line one\nline two",
            &"a".repeat(200),
        ] {
            let p = period(name, at(2026, 3, 15, 9, 0), at(2026, 3, 15, 9, 25), 1500);
            let path = append(d.path(), &p).unwrap();
            let rows = read(&path);
            let last = rows.last().unwrap();
            assert_eq!(last.len(), 7, "row must stay seven fields for {name:?}");
            assert_eq!(last[3], name);
        }
    }

    #[test]
    fn period_crossing_a_month_boundary_files_under_the_starting_month() {
        let d = TempDir::new();
        let p = period(
            "Late night",
            at(2026, 3, 31, 23, 50),
            at(2026, 4, 1, 0, 15),
            1500,
        );
        let path = append(d.path(), &p).unwrap();
        assert_eq!(path.file_name().unwrap(), "sessions-2026-03.csv");
        assert!(!d.path().join("sessions-2026-04.csv").exists());
    }

    #[test]
    fn separate_months_get_separate_files() {
        let d = TempDir::new();
        append(
            d.path(),
            &period("March", at(2026, 3, 15, 9, 0), at(2026, 3, 15, 9, 25), 1500),
        )
        .unwrap();
        append(
            d.path(),
            &period("April", at(2026, 4, 2, 9, 0), at(2026, 4, 2, 9, 25), 1500),
        )
        .unwrap();
        assert!(d.path().join("sessions-2026-03.csv").exists());
        assert!(d.path().join("sessions-2026-04.csv").exists());
    }

    #[test]
    fn timestamps_carry_a_utc_offset() {
        let d = TempDir::new();
        let p = period("Work", at(2026, 3, 15, 9, 0), at(2026, 3, 15, 9, 25), 1500);
        let path = append(d.path(), &p).unwrap();
        let rows = read(&path);
        for col in [0usize, 1] {
            let ts = &rows[1][col];
            // "2026-03-15T09:00:00" is 19 chars; anything valid and longer
            // carries an offset suffix rather than being naive local time.
            assert!(ts.len() > 19, "timestamp {ts} must carry an offset");
            DateTime::parse_from_rfc3339(ts).expect("valid RFC 3339");
        }
    }

    #[test]
    fn paused_seconds_accounts_for_the_gap() {
        // Runs 5 min, paused 30, runs 5, stopped: 40 minutes of span,
        // 10 minutes of work.
        let p = period(
            "Write specs",
            at(2026, 3, 15, 9, 0),
            at(2026, 3, 15, 9, 40),
            600,
        );
        assert_eq!(p.paused(), Duration::from_secs(1800));

        let d = TempDir::new();
        let path = append(d.path(), &p).unwrap();
        let rows = read(&path);
        assert_eq!(rows[1][5], "600");
        assert_eq!(rows[1][6], "1800");

        // The four columns must reconcile.
        let start = DateTime::parse_from_rfc3339(&rows[1][0]).unwrap();
        let end = DateTime::parse_from_rfc3339(&rows[1][1]).unwrap();
        let span = (end - start).num_seconds() as u64;
        let dur: u64 = rows[1][5].parse().unwrap();
        let paused: u64 = rows[1][6].parse().unwrap();
        assert_eq!(span, dur + paused);
    }

    #[test]
    fn a_period_with_no_pauses_records_zero_paused() {
        let p = period("Work", at(2026, 3, 15, 9, 0), at(2026, 3, 15, 9, 8), 480);
        assert_eq!(p.paused(), Duration::ZERO);
    }

    #[test]
    fn negative_span_is_clamped_to_zero() {
        // A clock jump could put the end before the start.
        let p = period("Work", at(2026, 3, 15, 9, 0), at(2026, 3, 15, 8, 0), 0);
        assert_eq!(p.paused(), Duration::ZERO);
    }

    #[test]
    fn current_month_path_does_not_create_a_file() {
        let d = TempDir::new();
        let now = at(2026, 3, 15, 9, 0);
        assert!(current_month_path(d.path(), now).is_none());
        assert!(!d.path().join("sessions-2026-03.csv").exists());

        append(
            d.path(),
            &period("Work", now, at(2026, 3, 15, 9, 25), 1500),
        )
        .unwrap();
        assert!(current_month_path(d.path(), now).is_some());
    }

    #[test]
    fn missing_directory_is_created() {
        let d = TempDir::new();
        let nested = d.path().join("a").join("b");
        let p = period("Work", at(2026, 3, 15, 9, 0), at(2026, 3, 15, 9, 25), 1500);
        assert!(append(&nested, &p).is_ok());
        assert!(nested.join("sessions-2026-03.csv").exists());
    }

    #[test]
    fn a_dst_spanning_period_keeps_each_timestamp_s_own_offset() {
        // Europe/Madrid springs forward 2026-03-29 02:00 -> 03:00. Whatever the
        // test machine's zone, both timestamps must independently parse and the
        // recorded duration must be the measured one, not the wall difference.
        let d = TempDir::new();
        let start = at(2026, 3, 29, 1, 30);
        let end = at(2026, 3, 29, 3, 30);
        let p = period("Across DST", start, end, 3600);
        let path = append(d.path(), &p).unwrap();
        let rows = read(&path);
        let s = DateTime::parse_from_rfc3339(&rows[1][0]).unwrap();
        let e = DateTime::parse_from_rfc3339(&rows[1][1]).unwrap();
        assert!(e > s);
        assert_eq!(rows[1][5], "3600", "duration is measured, not wall arithmetic");
    }
}
