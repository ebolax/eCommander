//! The `ecommander` binary: the window - two panels over `rc-engine`.

// A GUI program on Windows: no console window opens behind it. The price is that `--version`
// and `--help` print nothing when started from a console (it has none attached).
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(test, allow(dead_code, unused_imports))]

mod app;
mod format;
mod gpu_loss;
mod i18n;
mod keymap;
mod locale;
#[cfg(windows)]
mod native_window;
mod platform;
mod portable;
mod recover;
mod term;
mod theme;

use std::process::ExitCode;

use clap::Parser;

/// The version line of `--version`: the package version, the commit and the build time that
/// `build.rs` compiled in.
const LONG_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("RC_BUILD_COMMIT"),
    ", built ",
    env!("RC_BUILD_TIME"),
    ")"
);

#[derive(Parser)]
#[command(name = "ecommander", version, long_version = LONG_VERSION, about)]
struct Cli {}

fn main() -> ExitCode {
    // The About page and `app.about` name the build, in the window and over `ecommander mcp`.
    rc_engine::about::stamp_build(env!("RC_BUILD_COMMIT"), env!("RC_BUILD_TIME"));
    Cli::parse();
    // Where this process keeps its data - the profile, or `data` beside a portable copy
    // (RC-100-95) - before the update's recovery and before anything opens the database.
    portable::choose();
    match app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ecommander: {error}");
            ExitCode::FAILURE
        }
    }
}
