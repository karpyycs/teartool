// No console window behind the app. Debug builds keep it for their output.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(unsafe_code)]

#[cfg(windows)]
fn main() {
    tear_app::run_desktop();
}

#[cfg(not(windows))]
fn main() {}
