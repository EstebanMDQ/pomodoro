//! The period state machine.
//!
//! Owned entirely by the backend. No webview is guaranteed to exist, so nothing
//! here may depend on one.

use std::time::Duration;

use chrono::{DateTime, Local};
use serde::Serialize;

use crate::clock::SharedClock;

/// Fixed for now. Kept as named constants in one place so making them
/// configurable later is a narrow edit rather than a refactor.
pub const WORK_DURATION: Duration = Duration::from_secs(25 * 60);
pub const REST_DURATION: Duration = Duration::from_secs(5 * 60);

/// Menu bar width is shared and scarce, so the name is truncated there.
/// The tray menu shows the full name.
pub const TRAY_LABEL_BUDGET: usize = 20;
pub const MAX_NAME_LEN: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PeriodKind {
    Work,
    Rest,
}

impl PeriodKind {
    pub fn duration(self) -> Duration {
        match self {
            PeriodKind::Work => WORK_DURATION,
            PeriodKind::Rest => REST_DURATION,
        }
    }

    /// The label used when no task name is set.
    pub fn fallback_label(self) -> &'static str {
        match self {
            PeriodKind::Work => "Work",
            PeriodKind::Rest => "Rest",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            PeriodKind::Work => "work",
            PeriodKind::Rest => "rest",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Completed,
    Aborted,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Completed => "completed",
            Status::Aborted => "aborted",
        }
    }
}

/// A period that has finished and is ready to be written to the log.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedPeriod {
    pub kind: PeriodKind,
    pub name: String,
    pub started_at: DateTime<Local>,
    pub ended_at: DateTime<Local>,
    pub status: Status,
    pub duration: Duration,
}

impl FinishedPeriod {
    /// Paused time is not stored; it is whatever the wall-clock span does not
    /// account for. Deriving it guarantees the four columns always reconcile.
    pub fn paused(&self) -> Duration {
        let span = (self.ended_at - self.started_at)
            .to_std()
            .unwrap_or(Duration::ZERO);
        span.saturating_sub(self.duration)
    }
}

#[derive(Debug, Clone)]
struct Running {
    kind: PeriodKind,
    started_at: DateTime<Local>,
    /// Wall-clock deadline. Survives suspend; can be moved by a clock jump.
    ends_at: DateTime<Local>,
    /// Monotonic deadline. Immune to clock jumps; frozen during suspend.
    mono_ends_at: Duration,
    /// Running time accumulated in previous segments, before this one.
    ran_for: Duration,
    /// Monotonic reading when the current segment started.
    run_since: Duration,
    /// Wall-clock time this period has spent paused. Tracked separately from
    /// running time because suspend and pause both freeze the monotonic clock
    /// and are otherwise indistinguishable - yet a suspended period is still
    /// counting down while a paused one is not.
    paused_for: Duration,
}

#[derive(Debug, Clone)]
struct PausedPeriod {
    kind: PeriodKind,
    started_at: DateTime<Local>,
    remaining: Duration,
    ran_for: Duration,
    paused_for: Duration,
    /// Wall-clock instant this pause began, so its length can be added to
    /// `paused_for` on resume.
    paused_at: DateTime<Local>,
}

#[derive(Debug, Clone)]
enum State {
    Idle,
    Running(Running),
    Paused(PausedPeriod),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle,
    Running,
    Paused,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub phase: Phase,
    pub kind: Option<PeriodKind>,
    pub remaining_secs: Option<u64>,
    pub name: Option<String>,
    /// The name, or the period kind's fallback. Never truncated.
    pub label: String,
}

pub struct Timer {
    state: State,
    name: Option<String>,
    clock: SharedClock,
}

impl Timer {
    pub fn new(clock: SharedClock) -> Self {
        Self {
            state: State::Idle,
            name: None,
            clock,
        }
    }

    // --- naming ---------------------------------------------------------

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Trims, caps length, and treats an empty result as "no name", so
    /// clearing needs no separate command. Returns true if the name changed.
    pub fn set_name(&mut self, input: &str) -> bool {
        let trimmed = input.trim();
        let next = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.chars().take(MAX_NAME_LEN).collect::<String>())
        };
        let changed = next != self.name;
        self.name = next;
        changed
    }

    /// Used at startup to restore a persisted name without marking it dirty.
    pub fn restore_name(&mut self, name: Option<String>) {
        self.name = name.and_then(|n| {
            let t = n.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.chars().take(MAX_NAME_LEN).collect())
            }
        });
    }

    fn label_for(&self, kind: PeriodKind) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| kind.fallback_label().to_string())
    }

    // --- queries --------------------------------------------------------

    /// Remaining time is always derived, never accumulated.
    ///
    /// Both deadlines are consulted and the sooner one wins. The wall deadline
    /// alone would let a backwards clock jump extend the period; the monotonic
    /// deadline alone would freeze during suspend and never fire.
    fn remaining_of(&self, r: &Running) -> Duration {
        let wall = (r.ends_at - self.clock.now())
            .to_std()
            .unwrap_or(Duration::ZERO);
        let mono = r
            .mono_ends_at
            .saturating_sub(self.clock.monotonic());
        wall.min(mono)
    }

    fn current_ran_for(&self, r: &Running) -> Duration {
        r.ran_for
            .saturating_add(self.clock.monotonic().saturating_sub(r.run_since))
    }

    pub fn snapshot(&self) -> Snapshot {
        match &self.state {
            State::Idle => Snapshot {
                phase: Phase::Idle,
                kind: None,
                remaining_secs: None,
                name: self.name.clone(),
                label: self.label_for(PeriodKind::Work),
            },
            State::Running(r) => Snapshot {
                phase: Phase::Running,
                kind: Some(r.kind),
                remaining_secs: Some(self.remaining_of(r).as_secs()),
                name: self.name.clone(),
                label: self.label_for(r.kind),
            },
            State::Paused(p) => Snapshot {
                phase: Phase::Paused,
                kind: Some(p.kind),
                remaining_secs: Some(p.remaining.as_secs()),
                name: self.name.clone(),
                label: self.label_for(p.kind),
            },
        }
    }

    // --- transitions ----------------------------------------------------

    /// Starts a period, replacing any active one. The replaced period is
    /// returned so the caller can log it - it is never silently discarded.
    pub fn start(&mut self, kind: PeriodKind) -> Option<FinishedPeriod> {
        let displaced = self.resolve_active();
        let now = self.clock.now();
        let mono = self.clock.monotonic();
        let dur = kind.duration();
        self.state = State::Running(Running {
            kind,
            started_at: now,
            ends_at: now + chrono::Duration::from_std(dur).expect("period duration in range"),
            mono_ends_at: mono.saturating_add(dur),
            ran_for: Duration::ZERO,
            run_since: mono,
            paused_for: Duration::ZERO,
        });
        displaced
    }

    pub fn pause(&mut self) {
        if let State::Running(r) = &self.state {
            // A period whose deadline has already passed must complete, not
            // pause; the caller's tick will resolve it.
            let remaining = self.remaining_of(r);
            if remaining.is_zero() {
                return;
            }
            self.state = State::Paused(PausedPeriod {
                kind: r.kind,
                started_at: r.started_at,
                remaining,
                ran_for: self.current_ran_for(r),
                paused_for: r.paused_for,
                paused_at: self.clock.now(),
            });
        }
    }

    pub fn resume(&mut self) {
        if let State::Paused(p) = &self.state {
            let now = self.clock.now();
            let mono = self.clock.monotonic();
            let this_pause = (now - p.paused_at).to_std().unwrap_or(Duration::ZERO);
            self.state = State::Running(Running {
                kind: p.kind,
                started_at: p.started_at,
                ends_at: now
                    + chrono::Duration::from_std(p.remaining).expect("remaining in range"),
                mono_ends_at: mono.saturating_add(p.remaining),
                ran_for: p.ran_for,
                run_since: mono,
                paused_for: p.paused_for.saturating_add(this_pause),
            });
        }
    }

    /// Stops the active period. A stop that arrives after the deadline has
    /// already passed resolves as a completion at the deadline, not as an
    /// abort at the moment of the click.
    pub fn stop(&mut self) -> Option<FinishedPeriod> {
        self.resolve_active()
    }

    /// Called by the refresh loop. Resolves the period only if its deadline has
    /// passed, so it can be called freely without side effects.
    pub fn tick(&mut self) -> Option<FinishedPeriod> {
        let expired = match &self.state {
            State::Running(r) => self.remaining_of(r).is_zero(),
            _ => false,
        };
        if expired {
            self.resolve_active()
        } else {
            None
        }
    }

    /// Resolves whatever is active into a finished period and returns to Idle.
    /// Taking the state out first means a period can never resolve twice, even
    /// if a stop and the deadline race.
    fn resolve_active(&mut self) -> Option<FinishedPeriod> {
        let state = std::mem::replace(&mut self.state, State::Idle);
        match state {
            State::Idle => None,
            State::Running(r) => {
                let now = self.clock.now();
                let wall_expired = r.ends_at <= now;
                let mono_expired = self.clock.monotonic() >= r.mono_ends_at;
                let completed = wall_expired || mono_expired;

                let (ended_at, status, duration) = if completed {
                    // The deadline is the honest end instant: a period whose
                    // deadline passed during suspend ended then, not on wake.
                    // If only the monotonic deadline fired, the wall clock has
                    // jumped backwards and `now` is the better answer.
                    let ended_at = if wall_expired { r.ends_at } else { now };
                    // A completed period ran its full course, so its duration
                    // is measured on the wall clock minus time it spent paused.
                    // Monotonic time would under-report here, because it stops
                    // during suspend and a period can legitimately complete
                    // while the machine is asleep.
                    let span = (ended_at - r.started_at)
                        .to_std()
                        .unwrap_or(Duration::ZERO);
                    (
                        ended_at,
                        Status::Completed,
                        span.saturating_sub(r.paused_for),
                    )
                } else {
                    // Aborted periods measure from the monotonic clock: only
                    // time actually spent running counts, and a clock jump
                    // cannot inflate it.
                    (now, Status::Aborted, self.current_ran_for(&r))
                };

                Some(FinishedPeriod {
                    kind: r.kind,
                    name: self.label_for(r.kind),
                    started_at: r.started_at,
                    ended_at,
                    status,
                    duration,
                })
            }
            State::Paused(p) => Some(FinishedPeriod {
                kind: p.kind,
                name: self.label_for(p.kind),
                started_at: p.started_at,
                // Ending a paused period ends it now; the whole final pause
                // lands in paused_seconds, where it is visible rather than
                // silently counted as work.
                ended_at: self.clock.now(),
                status: Status::Aborted,
                duration: p.ran_for,
            }),
        }
    }
}

/// Truncates on character boundaries, not bytes, so a multi-byte name cannot
/// produce invalid UTF-8 in the menu bar.
pub fn truncate_label(s: &str, budget: usize) -> String {
    if s.chars().count() <= budget {
        return s.to_string();
    }
    let keep = budget.saturating_sub(1);
    let mut out: String = s.chars().take(keep).collect();
    out.push('…');
    out
}

pub fn format_mmss(d: Duration) -> String {
    let total = d.as_secs();
    format!("{:02}:{:02}", total / 60, total % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::test_clock::TestClock;
    use std::sync::Arc;

    fn timer() -> (Timer, Arc<TestClock>) {
        let c = TestClock::new();
        (Timer::new(c.clone()), c)
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    // --- transitions ----------------------------------------------------

    #[test]
    fn starts_work_from_idle() {
        let (mut t, _c) = timer();
        assert!(t.start(PeriodKind::Work).is_none());
        let s = t.snapshot();
        assert_eq!(s.phase, Phase::Running);
        assert_eq!(s.kind, Some(PeriodKind::Work));
        assert_eq!(s.remaining_secs, Some(25 * 60));
    }

    #[test]
    fn starts_rest_from_idle() {
        let (mut t, _c) = timer();
        t.start(PeriodKind::Rest);
        assert_eq!(t.snapshot().remaining_secs, Some(5 * 60));
    }

    #[test]
    fn starting_while_running_records_the_displaced_period() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(600));
        let displaced = t.start(PeriodKind::Rest).expect("displaced period returned");
        assert_eq!(displaced.status, Status::Aborted);
        assert_eq!(displaced.kind, PeriodKind::Work);
        assert_eq!(displaced.duration, secs(600));
        assert_eq!(t.snapshot().kind, Some(PeriodKind::Rest));
    }

    #[test]
    fn starting_while_paused_records_the_displaced_period() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(300));
        t.pause();
        c.advance(secs(1000));
        let displaced = t.start(PeriodKind::Work).expect("displaced period returned");
        assert_eq!(displaced.status, Status::Aborted);
        assert_eq!(displaced.duration, secs(300));
    }

    #[test]
    fn stop_returns_to_idle() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(60));
        assert!(t.stop().is_some());
        assert_eq!(t.snapshot().phase, Phase::Idle);
    }

    #[test]
    fn transitions_from_idle_are_inert() {
        let (mut t, _c) = timer();
        t.pause();
        t.resume();
        assert!(t.stop().is_none());
        assert!(t.tick().is_none());
        assert_eq!(t.snapshot().phase, Phase::Idle);
    }

    // --- pause / resume -------------------------------------------------

    #[test]
    fn pause_holds_remaining_and_resume_recomputes_the_deadline() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(13 * 60));
        t.pause();
        assert_eq!(t.snapshot().remaining_secs, Some(12 * 60));
        c.advance(secs(3600));
        assert_eq!(t.snapshot().remaining_secs, Some(12 * 60));
        t.resume();
        assert_eq!(t.snapshot().remaining_secs, Some(12 * 60));
    }

    #[test]
    fn ten_pause_resume_cycles_do_not_drift() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        for _ in 0..10 {
            c.advance(secs(30));
            t.pause();
            c.advance(secs(120));
            t.resume();
        }
        // 10 * 30s of running time consumed, nothing lost to the pauses.
        assert_eq!(t.snapshot().remaining_secs, Some(25 * 60 - 300));
    }

    #[test]
    fn paused_period_never_expires() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(24 * 60));
        t.pause();
        c.advance(secs(10 * 3600));
        assert!(t.tick().is_none());
        assert_eq!(t.snapshot().phase, Phase::Paused);
        assert_eq!(t.snapshot().remaining_secs, Some(60));
    }

    #[test]
    fn accumulated_running_time_excludes_pauses() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(300));
        t.pause();
        c.advance(secs(1800));
        t.resume();
        c.advance(secs(300));
        let f = t.stop().expect("finished");
        assert_eq!(f.duration, secs(600));
        assert_eq!(f.paused(), secs(1800));
    }

    #[test]
    fn started_at_survives_pause_resume_and_rename() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        let started = t.clock.now();
        c.advance(secs(60));
        t.pause();
        c.advance(secs(60));
        t.resume();
        t.set_name("Write specs");
        c.advance(secs(60));
        let f = t.stop().expect("finished");
        assert_eq!(f.started_at, started);
    }

    // --- sleep / clock behaviour ----------------------------------------

    #[test]
    fn sleep_before_the_deadline_consumes_wall_time() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.suspend(secs(300));
        assert_eq!(t.snapshot().remaining_secs, Some(20 * 60));
    }

    #[test]
    fn sleep_past_the_deadline_completes_at_the_deadline() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(120));
        c.suspend(secs(3 * 3600));
        let f = t.tick().expect("completed on wake");
        assert_eq!(f.status, Status::Completed);
        // Ends at its own deadline, not at wake time, and is nowhere near
        // three hours long.
        assert_eq!(f.duration, WORK_DURATION);
        assert_eq!(
            (f.ended_at - f.started_at).to_std().unwrap(),
            WORK_DURATION
        );
        assert!(f.duration < secs(3 * 3600));
    }

    #[test]
    fn backwards_clock_jump_does_not_extend_the_period() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(600));
        c.jump_wall(chrono::Duration::hours(-1));
        // Wall clock alone would now report over an hour remaining.
        assert_eq!(t.snapshot().remaining_secs, Some(15 * 60));
    }

    #[test]
    fn forwards_clock_jump_completes_without_recording_the_jump() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(120));
        c.jump_wall(chrono::Duration::hours(3));
        let f = t.tick().expect("completed");
        assert_eq!(f.status, Status::Completed);
        assert!(f.duration < secs(3 * 3600), "duration {:?}", f.duration);
        assert_eq!(f.duration, WORK_DURATION);
    }

    #[test]
    fn aborting_after_a_forwards_jump_does_not_count_the_jump_as_work() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(120));
        // Jump forward, but not past the deadline.
        c.jump_wall(chrono::Duration::minutes(10));
        let f = t.stop().expect("finished");
        assert_eq!(f.status, Status::Aborted);
        assert_eq!(f.duration, secs(120));
    }

    #[test]
    fn duration_is_never_negative() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(60));
        c.jump_wall(chrono::Duration::hours(-5));
        let f = t.stop().expect("finished");
        assert!(f.duration >= Duration::ZERO);
        assert!(f.paused() >= Duration::ZERO);
    }

    // --- deadline precedence --------------------------------------------

    #[test]
    fn stop_after_the_deadline_records_a_completion() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(WORK_DURATION + secs(2));
        let f = t.stop().expect("finished");
        assert_eq!(f.status, Status::Completed);
        assert_eq!(f.ended_at - f.started_at, chrono::Duration::minutes(25));
    }

    #[test]
    fn stop_before_the_deadline_records_an_abort() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(22 * 60));
        let f = t.stop().expect("finished");
        assert_eq!(f.status, Status::Aborted);
    }

    #[test]
    fn a_period_resolves_exactly_once() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(WORK_DURATION);
        assert!(t.tick().is_some());
        assert!(t.tick().is_none());
        assert!(t.stop().is_none());
    }

    #[test]
    fn tick_is_inert_before_the_deadline() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(60));
        assert!(t.tick().is_none());
        assert_eq!(t.snapshot().phase, Phase::Running);
    }

    #[test]
    fn completed_period_that_was_paused_does_not_count_the_pause_as_work() {
        // The wall-clock span is 55 minutes; only 25 of them were worked.
        // Recording 55 would be the same lie as a three-hour pomodoro.
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(5 * 60));
        t.pause();
        c.advance(secs(30 * 60));
        t.resume();
        c.advance(secs(20 * 60));
        let f = t.tick().expect("completed");
        assert_eq!(f.status, Status::Completed);
        assert_eq!(f.duration, WORK_DURATION);
        assert_eq!(f.paused(), secs(30 * 60));
        assert_eq!(
            (f.ended_at - f.started_at).to_std().unwrap(),
            secs(55 * 60),
            "timestamps bracket the period, they do not measure it"
        );
    }

    #[test]
    fn a_period_suspended_through_its_deadline_is_not_treated_as_paused() {
        // Suspend and pause both freeze the monotonic clock. Only one of them
        // means the user stopped working.
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(120));
        c.suspend(secs(3 * 3600));
        let f = t.tick().expect("completed on wake");
        assert_eq!(f.duration, WORK_DURATION);
        assert_eq!(f.paused(), Duration::ZERO);
    }

    #[test]
    fn completed_period_that_never_paused_runs_its_full_length() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(WORK_DURATION);
        let f = t.tick().expect("completed");
        assert_eq!(f.duration, WORK_DURATION);
        assert_eq!(f.paused(), Duration::ZERO);
    }

    // --- naming ---------------------------------------------------------

    #[test]
    fn name_is_trimmed() {
        let (mut t, _c) = timer();
        t.set_name("  Write specs  ");
        assert_eq!(t.name(), Some("Write specs"));
    }

    #[test]
    fn whitespace_only_name_clears() {
        let (mut t, _c) = timer();
        t.set_name("Write specs");
        t.set_name("  \t ");
        assert_eq!(t.name(), None);
    }

    #[test]
    fn empty_name_clears() {
        let (mut t, _c) = timer();
        t.set_name("Write specs");
        t.set_name("");
        assert_eq!(t.name(), None);
    }

    #[test]
    fn overlong_name_is_capped() {
        let (mut t, _c) = timer();
        let long = "a".repeat(500);
        t.set_name(&long);
        assert_eq!(t.name().map(|n| n.chars().count()), Some(MAX_NAME_LEN));
    }

    #[test]
    fn unnamed_periods_fall_back_by_kind() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(60));
        assert_eq!(t.stop().unwrap().name, "Work");
        t.start(PeriodKind::Rest);
        c.advance(secs(60));
        assert_eq!(t.stop().unwrap().name, "Rest");
    }

    #[test]
    fn name_is_sticky_across_periods_and_rest_inherits_it() {
        let (mut t, c) = timer();
        t.set_name("Write specs");
        t.start(PeriodKind::Work);
        c.advance(WORK_DURATION);
        assert_eq!(t.tick().unwrap().name, "Write specs");

        t.start(PeriodKind::Rest);
        c.advance(REST_DURATION);
        let rest = t.tick().unwrap();
        assert_eq!(rest.name, "Write specs");
        assert_eq!(rest.kind, PeriodKind::Rest);

        // Still set after both periods finished.
        assert_eq!(t.name(), Some("Write specs"));
    }

    #[test]
    fn renaming_mid_period_does_not_move_the_deadline() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(60));
        let before = t.snapshot().remaining_secs;
        t.set_name("Write specs");
        assert_eq!(t.snapshot().remaining_secs, before);
        assert_eq!(t.snapshot().phase, Phase::Running);
    }

    #[test]
    fn renaming_while_paused_keeps_it_paused() {
        let (mut t, c) = timer();
        t.start(PeriodKind::Work);
        c.advance(secs(60));
        t.pause();
        t.set_name("Write specs");
        assert_eq!(t.snapshot().phase, Phase::Paused);
        assert_eq!(t.snapshot().label, "Write specs");
    }

    #[test]
    fn restore_name_ignores_blank_and_caps_length() {
        let (mut t, _c) = timer();
        t.restore_name(Some("   ".into()));
        assert_eq!(t.name(), None);
        t.restore_name(Some("x".repeat(500)));
        assert_eq!(t.name().map(|n| n.chars().count()), Some(MAX_NAME_LEN));
    }

    // --- formatting -----------------------------------------------------

    #[test]
    fn truncation_is_char_safe_and_within_budget() {
        assert_eq!(truncate_label("short", 20), "short");
        let long = "Write the specification document";
        let out = truncate_label(long, TRAY_LABEL_BUDGET);
        assert_eq!(out.chars().count(), TRAY_LABEL_BUDGET);
        assert!(out.ends_with('…'));

        // Multi-byte input must not panic or produce invalid UTF-8.
        let emoji = "🍅".repeat(50);
        let out = truncate_label(&emoji, TRAY_LABEL_BUDGET);
        assert_eq!(out.chars().count(), TRAY_LABEL_BUDGET);
    }

    #[test]
    fn mmss_formatting() {
        assert_eq!(format_mmss(secs(18 * 60 + 42)), "18:42");
        assert_eq!(format_mmss(secs(0)), "00:00");
        assert_eq!(format_mmss(secs(5)), "00:05");
    }
}
