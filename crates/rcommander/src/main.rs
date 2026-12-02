//! The `ecommander` binary: the window without a subcommand - two panels over `rc-engine`,
//! and a backup of the database with `backup <target>`.

// A GUI program on Windows: no console window opens behind it. The price is that `--version`
// and `--help` print nothing when started from a console (it has none attached); `backup`
// attaches to its caller's console (`console.rs`).
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(test, allow(dead_code, unused_imports))]

mod app;
mod backup_cli;
mod console;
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
mod update_cli;

use std::{path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};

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
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    // The hidden `--screenshots` run (RC-100-45).
}

#[derive(Subcommand)]
enum Command {
    /// Back up the database to a file, or to a folder under a generated name; works while the
    /// window runs. Exits with 0 only for a backup that passed its integrity check.
    Backup {
        /// The backup file, or a folder for ecommander-YYYYMMDD-HHMMSS.db.
        target: PathBuf,
        /// Replace the file if it exists.
        #[arg(long)]
        overwrite: bool,
    },
    /// The updater the window starts from a copy of itself (RC-100-06); hidden.
    #[command(hide = true)]
    ApplyUpdate {
        #[arg(long)]
        journal: PathBuf,
    },
    /// How the update check takes this installation (RC-100-52), for the package channels' CI;
    /// hidden.
    #[command(hide = true)]
    InstallKind,
}

fn main() -> ExitCode {
    // The About page and `app.about` name the build, in the window and over `ecommander mcp`.
    rc_engine::about::stamp_build(env!("RC_BUILD_COMMIT"), env!("RC_BUILD_TIME"));
    let cli = Cli::parse();
    // Where this process keeps its data - the profile, or `data` beside a portable copy
    // (RC-100-95) - before the update's recovery and before anything opens the database.
    portable::choose();
    match cli.command {
        // An update the last run left half done ends before the window and its database open.
        None if update_cli::recover_before_window() => ExitCode::SUCCESS,
        None => match app::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ecommander: {error}");
                ExitCode::FAILURE
            }
        },
        Some(Command::Backup { target, overwrite }) => backup_cli::run(&target, overwrite),
        Some(Command::ApplyUpdate { journal }) => update_cli::apply(&journal),
        Some(Command::InstallKind) => update_cli::print_install_kind(),
    }
}
