//! Two clocks, because neither one alone is correct.
//!
//! The wall clock owns deadlines: it keeps running while the machine is
//! suspended, which is the case that actually happens every day. It is also
//! free to jump, so it must never be used to measure work done.
//!
//! The monotonic clock owns accumulated running time: it cannot jump, so a
//! clock correction can never fabricate hours of recorded work. It stops during
//! suspend, which is exactly why it does not own deadlines.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};

pub trait Clock: Send + Sync {
    /// Local wall-clock time. May jump forwards or backwards.
    fn now(&self) -> DateTime<Local>;
    /// Elapsed time since an arbitrary fixed origin. Never decreases, never
    /// jumps, does not advance while the machine is suspended.
    fn monotonic(&self) -> Duration;
}

pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Local> {
        // Resolved per call, so a daylight-saving transition during a long
        // running session is picked up rather than cached at startup.
        Local::now()
    }

    fn monotonic(&self) -> Duration {
        self.origin.elapsed()
    }
}

pub type SharedClock = Arc<dyn Clock>;

#[cfg(test)]
pub mod test_clock {
    use super::*;
    use chrono::TimeZone;
    use parking_lot::Mutex;

    /// A clock whose two hands move independently, so tests can simulate
    /// suspend (wall advances, monotonic does not) and clock jumps (wall
    /// changes, monotonic does not).
    pub struct TestClock {
        inner: Mutex<(DateTime<Local>, Duration)>,
    }

    impl TestClock {
        pub fn new() -> Arc<Self> {
            let start = Local
                .with_ymd_and_hms(2026, 3, 15, 9, 0, 0)
                .single()
                .expect("unambiguous test start time");
            Arc::new(Self {
                inner: Mutex::new((start, Duration::ZERO)),
            })
        }

        /// Normal passage of time: both hands advance together.
        pub fn advance(&self, by: Duration) {
            let mut g = self.inner.lock();
            g.0 += chrono::Duration::from_std(by).expect("test duration in range");
            g.1 += by;
        }

        /// Machine suspends: wall time passes, monotonic time does not.
        pub fn suspend(&self, by: Duration) {
            let mut g = self.inner.lock();
            g.0 += chrono::Duration::from_std(by).expect("test duration in range");
        }

        /// System clock is corrected: wall time jumps, monotonic is unaffected.
        pub fn jump_wall(&self, by: chrono::Duration) {
            let mut g = self.inner.lock();
            g.0 += by;
        }
    }

    impl Clock for TestClock {
        fn now(&self) -> DateTime<Local> {
            self.inner.lock().0
        }

        fn monotonic(&self) -> Duration {
            self.inner.lock().1
        }
    }
}
