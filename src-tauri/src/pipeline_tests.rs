//! End-to-end tests of the timer -> log pipeline.
//!
//! Everything except the tray and the webview, which cannot be driven from a
//! test. These exercise the same call sequence the menu handlers use.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::clock::test_clock::TestClock;
use crate::log;
use crate::timer::{PeriodKind, Timer, REST_DURATION, WORK_DURATION};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("pomodoro-e2e-{}-{}", std::process::id(), n));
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

/// Reads back every data row as a map of column name to value.
fn rows(dir: &Path) -> Vec<Vec<(String, String)>> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "csv"))
        .collect();
    files.sort();

    let mut out = Vec::new();
    for f in files {
        let text = fs::read_to_string(&f).unwrap();
        let mut rdr = csv::Reader::from_reader(text.as_bytes());
        let headers = rdr.headers().unwrap().clone();
        for rec in rdr.records() {
            let rec = rec.unwrap();
            out.push(
                headers
                    .iter()
                    .zip(rec.iter())
                    .map(|(h, v)| (h.to_string(), v.to_string()))
                    .collect(),
            );
        }
    }
    out
}

fn get<'a>(row: &'a [(String, String)], key: &str) -> &'a str {
    &row.iter().find(|(k, _)| k == key).expect("column present").1
}

fn setup() -> (TempDir, Timer, Arc<TestClock>) {
    let d = TempDir::new();
    let c = TestClock::new();
    (d, Timer::new(c.clone()), c)
}

/// Mirrors what the menu handlers do: resolve, then write whatever came back.
fn write(dir: &Path, finished: Option<crate::timer::FinishedPeriod>) {
    if let Some(p) = finished {
        log::append(dir, &p).unwrap();
    }
}

#[test]
fn a_completed_work_period_produces_one_well_formed_row() {
    let (d, mut t, c) = setup();
    t.set_name("Write specs");
    t.start(PeriodKind::Work);
    c.advance(WORK_DURATION);
    write(d.path(), t.tick());

    let rows = rows(d.path());
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!(get(r, "kind"), "work");
    assert_eq!(get(r, "name"), "Write specs");
    assert_eq!(get(r, "status"), "completed");
    assert_eq!(get(r, "duration_seconds"), "1500");
    assert_eq!(get(r, "paused_seconds"), "0");
}

#[test]
fn a_full_work_rest_cycle_records_both_periods_under_one_name() {
    let (d, mut t, c) = setup();
    t.set_name("Write specs");

    t.start(PeriodKind::Work);
    c.advance(WORK_DURATION);
    write(d.path(), t.tick());

    t.start(PeriodKind::Rest);
    c.advance(REST_DURATION);
    write(d.path(), t.tick());

    let rows = rows(d.path());
    assert_eq!(rows.len(), 2);
    assert_eq!(get(&rows[0], "kind"), "work");
    assert_eq!(get(&rows[1], "kind"), "rest");
    // The name is sticky, and rest inherits it.
    assert!(rows.iter().all(|r| get(r, "name") == "Write specs"));
}

#[test]
fn stopping_early_records_an_aborted_row_with_real_elapsed_time() {
    let (d, mut t, c) = setup();
    t.start(PeriodKind::Work);
    c.advance(Duration::from_secs(8 * 60));
    write(d.path(), t.stop());

    let rows = rows(d.path());
    assert_eq!(rows.len(), 1);
    assert_eq!(get(&rows[0], "status"), "aborted");
    assert_eq!(get(&rows[0], "duration_seconds"), "480");
    assert_eq!(get(&rows[0], "name"), "Work", "unnamed falls back by kind");
}

#[test]
fn replacing_an_active_period_records_it_rather_than_discarding_it() {
    let (d, mut t, c) = setup();
    t.start(PeriodKind::Work);
    c.advance(Duration::from_secs(10 * 60));
    // Starting a rest while work is running.
    write(d.path(), t.start(PeriodKind::Rest));
    c.advance(REST_DURATION);
    write(d.path(), t.tick());

    let rows = rows(d.path());
    assert_eq!(rows.len(), 2, "the displaced period must not vanish");
    assert_eq!(get(&rows[0], "status"), "aborted");
    assert_eq!(get(&rows[0], "duration_seconds"), "600");
    assert_eq!(get(&rows[1], "status"), "completed");
}

#[test]
fn quitting_mid_period_records_the_work_done() {
    let (d, mut t, c) = setup();
    t.set_name("Write specs");
    t.start(PeriodKind::Work);
    c.advance(Duration::from_secs(24 * 60));
    // What the Quit handler and the signal handler both do.
    write(d.path(), t.stop());

    let rows = rows(d.path());
    assert_eq!(rows.len(), 1);
    assert_eq!(get(&rows[0], "status"), "aborted");
    assert_eq!(get(&rows[0], "duration_seconds"), "1440");
}

#[test]
fn quitting_while_idle_records_nothing() {
    let (d, mut t, _c) = setup();
    write(d.path(), t.stop());
    assert!(rows(d.path()).is_empty());
    assert!(log::current_month_path(d.path(), chrono::Local::now()).is_none());
}

#[test]
fn a_paused_period_separates_work_from_pause_in_the_row() {
    let (d, mut t, c) = setup();
    t.start(PeriodKind::Work);
    c.advance(Duration::from_secs(5 * 60));
    t.pause();
    c.advance(Duration::from_secs(30 * 60));
    t.resume();
    c.advance(Duration::from_secs(5 * 60));
    write(d.path(), t.stop());

    let r = &rows(d.path())[0];
    assert_eq!(get(r, "duration_seconds"), "600");
    assert_eq!(get(r, "paused_seconds"), "1800");

    // The four columns must reconcile: span == work + pause.
    let s = chrono::DateTime::parse_from_rfc3339(get(r, "started_at")).unwrap();
    let e = chrono::DateTime::parse_from_rfc3339(get(r, "ended_at")).unwrap();
    let span = (e - s).num_seconds();
    let dur: i64 = get(r, "duration_seconds").parse().unwrap();
    let paused: i64 = get(r, "paused_seconds").parse().unwrap();
    assert_eq!(span, dur + paused);
}

#[test]
fn sleeping_through_a_period_does_not_produce_a_three_hour_pomodoro() {
    let (d, mut t, c) = setup();
    t.start(PeriodKind::Work);
    c.advance(Duration::from_secs(120));
    c.suspend(Duration::from_secs(3 * 3600));
    write(d.path(), t.tick());

    let r = &rows(d.path())[0];
    assert_eq!(get(r, "status"), "completed");
    assert_eq!(get(r, "duration_seconds"), "1500");
    assert_eq!(get(r, "paused_seconds"), "0");
}

#[test]
fn many_periods_append_to_one_file_with_a_single_header() {
    let (d, mut t, c) = setup();
    for _ in 0..5 {
        t.start(PeriodKind::Work);
        c.advance(WORK_DURATION);
        write(d.path(), t.tick());
    }

    assert_eq!(rows(d.path()).len(), 5);
    let file = log::current_month_path(d.path(), c_now(&c)).expect("this month's file exists");
    let text = fs::read_to_string(file).unwrap();
    assert_eq!(
        text.lines().filter(|l| l.starts_with("started_at")).count(),
        1
    );
}

fn c_now(c: &Arc<TestClock>) -> chrono::DateTime<chrono::Local> {
    use crate::clock::Clock;
    c.now()
}

#[test]
fn the_name_persists_across_a_simulated_restart() {
    let (d, mut t, _c) = setup();
    t.set_name("Write specs");
    crate::name_store::save(d.path(), t.name()).unwrap();

    // New Timer, as after a relaunch.
    let mut t2 = Timer::new(TestClock::new());
    t2.restore_name(crate::name_store::load(d.path()));
    assert_eq!(t2.name(), Some("Write specs"));

    t2.set_name("");
    crate::name_store::save(d.path(), t2.name()).unwrap();
    let mut t3 = Timer::new(TestClock::new());
    t3.restore_name(crate::name_store::load(d.path()));
    assert_eq!(t3.name(), None, "clearing must survive a restart too");
}

#[test]
fn a_write_failure_is_reported_rather_than_panicking() {
    let (d, mut t, c) = setup();
    // A path that cannot be a directory, because a file already occupies it.
    let blocked = d.path().join("blocked");
    fs::write(&blocked, b"not a directory").unwrap();

    t.start(PeriodKind::Work);
    c.advance(WORK_DURATION);
    let finished = t.tick().expect("period completed");

    let err = log::append(&blocked, &finished);
    assert!(err.is_err(), "append must surface the failure");
    // The timer is unaffected and still usable.
    t.start(PeriodKind::Rest);
    assert!(t.snapshot().remaining_secs.is_some());
}
