//! The login command `zt autostart on` registers: it starts the ZT service when the user signs
//! in. It is a window-less program, so signing in flashes no console; the work is done by the
//! `zt` binary beside it, run without a console window, which records the outcome in
//! `autostart.log` in the config directory.
//! Launcher failures also go to `autostart-launch.log` in that directory.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let inherited = env::var_os("ZT_CONFIG_DIR").map(PathBuf::from);
    let config = match args.as_slice() {
        [] => inherited,
        [flag, dir] if flag == "--config-dir" => Some(PathBuf::from(dir)),
        _ => {
            report_error(inherited.as_deref(), "usage: zt-boot [--config-dir path]");
            std::process::exit(1);
        }
    };
    let config_dir = match config.as_deref().map(std::path::absolute).transpose() {
        Ok(dir) => dir,
        Err(error) => {
            report_error(config.as_deref(), &format!("resolve config directory: {error}"));
            std::process::exit(1);
        }
    };
    std::process::exit(launch(config_dir.as_deref()));
}

fn launch(config_dir: Option<&Path>) -> i32 {
    let zt = match env::current_exe() {
        Ok(exe) => exe.with_file_name(format!("zt{}", env::consts::EXE_SUFFIX)),
        Err(error) => {
            report_error(config_dir, &format!("locate zt-boot executable: {error}"));
            return 1;
        }
    };
    let mut command = Command::new(&zt);
    command
        .arg("__boot")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(dir) = config_dir {
        command.env("ZT_CONFIG_DIR", dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match command.output() {
        Ok(output) if output.status.success() => 0,
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let mut message = format!("{} __boot exited with {}", zt.display(), output.status);
            if !stderr.trim().is_empty() {
                message.push_str(&format!(": {}", stderr.trim()));
            }
            report_error(config_dir, &message);
            output.status.code().unwrap_or(1)
        }
        Err(error) => {
            report_error(config_dir, &format!("launch {} __boot: {error}", zt.display()));
            1
        }
    }
}

fn report_error(config_dir: Option<&Path>, error: &str) {
    let line = format!("zt-boot: {error}");
    let _ = writeln!(io::stderr().lock(), "{line}");
    let Some(dir) = config_dir.map(Path::to_path_buf).or_else(default_config_dir) else {
        return;
    };
    let path = dir.join("autostart-launch.log");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let recorded = fs::create_dir_all(&dir).and_then(|()| {
        let mut file = fs::OpenOptions::new().create(true).append(true).open(&path)?;
        writeln!(file, "{now} {}", line.replace(['\r', '\n'], " "))
    });
    if let Err(error) = recorded {
        let _ = writeln!(io::stderr().lock(), "zt-boot: write {}: {error}", path.display());
    }
}

fn default_config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let dir = PathBuf::from(env::var_os("APPDATA")?);
    #[cfg(not(windows))]
    let dir = PathBuf::from(env::var_os("HOME")?).join(".config");
    Some(dir.join("zt"))
}
