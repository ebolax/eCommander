//! The `ecommander` binary: the window - two panels over `rc-engine`.

#![cfg_attr(
    test,
    allow(dead_code, unused_imports, reason = "the binary's tests drive the app")
)]

mod app;
mod format;
mod gpu_loss;
mod i18n;
mod keymap;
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
    if let Some(code) = rc_vfs::privileged::helper_entry() {
        return ExitCode::from(code as u8);
    }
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
