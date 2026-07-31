//! Persistence for the current task name.
//!
//! Kept deliberately separate from the session log: the log is an append-only
//! record of the past, the name is mutable present state. Mixing them would
//! mean rewriting log files.
//!
//! The name is sticky across periods by design, so holding it only in memory
//! would still clear it on every launch - anyone who shuts down at the end of
//! the day would retype it every morning.

use std::fs;
use std::path::{Path, PathBuf};

const FILE: &str = "current-task.json";

#[derive(serde::Serialize, serde::Deserialize)]
struct Stored {
    name: Option<String>,
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Loads the stored name. This state is worth nothing, so a missing,
/// unreadable, or malformed file is simply "no name set" and must never be a
/// reason the application fails to start.
pub fn load(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(path(dir)).ok()?;
    let stored: Stored = serde_json::from_str(&text).ok()?;
    stored.name.filter(|n| !n.trim().is_empty())
}

/// Persists the name, including the cleared state, so clearing survives a
/// restart rather than resurrecting the previous name.
pub fn save(dir: &Path, name: Option<&str>) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let stored = Stored {
        name: name.map(|s| s.to_string()),
    };
    let text = serde_json::to_string(&stored)?;
    fs::write(path(dir), text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir()
                .join(format!("pomodoro-name-{}-{}", std::process::id(), n));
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

    #[test]
    fn round_trips_a_name() {
        let d = TempDir::new();
        save(d.path(), Some("Write specs")).unwrap();
        assert_eq!(load(d.path()), Some("Write specs".to_string()));
    }

    #[test]
    fn cleared_name_stays_cleared() {
        let d = TempDir::new();
        save(d.path(), Some("Write specs")).unwrap();
        save(d.path(), None).unwrap();
        assert_eq!(load(d.path()), None);
    }

    #[test]
    fn missing_file_is_no_name() {
        let d = TempDir::new();
        assert_eq!(load(d.path()), None);
    }

    #[test]
    fn malformed_file_is_no_name_and_does_not_panic() {
        let d = TempDir::new();
        fs::write(path(d.path()), "{ this is not json").unwrap();
        assert_eq!(load(d.path()), None);

        fs::write(path(d.path()), "[]").unwrap();
        assert_eq!(load(d.path()), None);
    }

    #[test]
    fn blank_stored_name_is_treated_as_unset() {
        let d = TempDir::new();
        fs::write(path(d.path()), r#"{"name":"   "}"#).unwrap();
        assert_eq!(load(d.path()), None);
    }

    #[test]
    fn missing_directory_is_created_on_save() {
        let d = TempDir::new();
        let nested = d.path().join("x").join("y");
        save(&nested, Some("Write specs")).unwrap();
        assert_eq!(load(&nested), Some("Write specs".to_string()));
    }
}
