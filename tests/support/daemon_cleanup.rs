//! Stops a test daemon and waits until its files are unlocked before `TempDir` drops on Windows.
//! Without waiting past the daemon's 250ms shutdown poll, `TempDir::drop()` silently fails on
//! locked `zt.daemon.lock`/`zt.sqlite3`/`zt.log` handles and leaks `.tmp*` directories.

use std::fs::{self, OpenOptions};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

#[allow(dead_code)]
pub fn stop_and_wait(archive_root: &Path) {
    let _ = fs::remove_file(archive_root.join("zt.pid"));
    if !archive_root.is_dir() {
        return;
    }
    let run_path = archive_root.join("zt.daemon.run");
    let lock_path = archive_root.join("zt.daemon.lock");
    if !run_path.exists() && !lock_path.exists() {
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let lock_free = match OpenOptions::new().read(true).write(true).open(&lock_path) {
            Ok(file) => file.try_lock().is_ok(),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => true,
            Err(_) => false,
        };
        if !run_path.exists() && lock_free {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(20));
}
