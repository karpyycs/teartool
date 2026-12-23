//! Everything that talks to Windows. The UI only ever goes through [`engine`]; each `*_win`
//! module owns one subsystem, and every call that changes the PC is gated by [`live`].

use std::sync::OnceLock;

/// The web build replaces this module with a sandbox (`web.rs`).
pub const SANDBOX: bool = false;

/// Process creation flag that keeps helper console programs from flashing a window.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// True when Tear may change this PC. Unit tests and `TEAR_DRY_RUN=1` runs may only read.
pub fn live() -> bool {
    may_change_pc(cfg!(test), std::env::var_os("TEAR_DRY_RUN").as_deref())
}

/// Any value of the variable counts, so a typo can never turn a dry run into a real one.
fn may_change_pc(testing: bool, dry_run: Option<&std::ffi::OsStr>) -> bool {
    !testing && dry_run.is_none()
}

#[cfg(test)]
#[test]
fn dry_run_variable_blocks_changes() {
    assert!(may_change_pc(false, None));
    for value in ["1", "0", ""] {
        assert!(!may_change_pc(false, Some(value.as_ref())));
    }
    assert!(!may_change_pc(true, None));
}

static UI_WAKER: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Installs the function background workers call after queueing something for `state::poll`.
pub fn set_ui_waker(wake: impl Fn() + Send + Sync + 'static) {
    let _ = UI_WAKER.set(Box::new(wake));
}

/// Wakes the window so `state::poll` drains worker channels. Does nothing in tests.
pub fn wake_ui() {
    if let Some(wake) = UI_WAKER.get() {
        wake();
    }
}

/// Null-terminated UTF-16 for the `W` APIs.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Runs a hidden console program that only reads state.
pub fn query_hidden(program: &str, args: &[&str]) -> Result<std::process::Output, String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("{program} could not start: {e}"))
}

/// Runs a hidden console program that changes the PC. Does nothing unless [`live`].
pub fn run_hidden(program: &str, args: &[&str]) -> Result<(), String> {
    if !live() {
        return Ok(());
    }
    let out = query_hidden(program, args)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("{program} failed (code {})", out.status.code().unwrap_or(-1)))
    }
}

/// Turns a Win32 error code into a short sentence.
pub fn win_error(what: &str, code: u32) -> String {
    match code {
        5 => format!("{what}: access denied. Run Tear as administrator."),
        _ => format!("{what} failed (error {code})"),
    }
}

pub mod admin;
pub mod audio;
pub mod backup;
pub mod cleanup_win;
pub mod cues;
pub mod debloat_win;
pub mod engine;
pub mod messages;
pub mod network_win;
pub mod nvidia_win;
pub mod power_win;
pub mod reg_win;
pub mod services_win;
pub mod startup_win;
pub mod telemetry_win;
pub mod tweaks_win;
