//! The dialog's work off the UI thread: reading what it shows and storing what changed.
//! Every failure is a stable error code, which the dialog shows as its message.

use std::collections::BTreeMap;

use rc_db::Db;
use rc_engine::{
    Command, Engine, EngineError, Outcome,
    settings::{
        ALTERNATE_ROWS_KEY, DEFAULT_FONT_SIZE, KEYMAP_KEY, LIST_FONT_KEY, LIST_FONT_SIZE_KEY,
        ROW_HEIGHT_PADDING_KEY, TERMINAL_FONT_KEY, TERMINAL_FONT_SIZE_KEY, THEME_KEY, is_protected,
        stored_bool, stored_setting,
    },
};

use super::draft::{Changes, Loaded};
use crate::recover::LogPanic as _;
use crate::theme::{
    ThemeChoice,
    fonts::{self, Fonts, Names},
};

fn code(error: &EngineError) -> &'static str {
    error.code()
}

/// Every setting, the retention limits, the shells and workspaces.
pub async fn load(engine: Engine, _db: Db) -> Result<Loaded, &'static str> {
    let Outcome::Settings { settings: values } = engine
        .dispatch(Command::GetSettings { key: None })
        .await
        .map_err(|error| code(&error))?
    else {
        return Err("database_error");
    };
    let Outcome::Retention { tables: retention } = engine
        .dispatch(Command::GetRetention)
        .await
        .map_err(|error| code(&error))?
    else {
        return Err("database_error");
    };
    let shells = match engine.dispatch(Command::ListTerminals {}).await {
        Ok(Outcome::Terminals { shells, .. }) => shells.into_iter().map(|shell| shell.id).collect(),
        _ => Vec::new(),
    };
    let workspaces = match engine.dispatch(Command::ListWorkspaces {}).await {
        Ok(Outcome::Workspaces(outcome)) => {
            if let rc_engine::WorkspacesOutcome::List { workspaces } = *outcome {
                workspaces
                    .into_iter()
                    .map(|ws| (ws.name, ws.id.to_string()))
                    .collect()
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    };
    Ok(Loaded {
        values,
        retention,
        shells,
        workspaces,
        fonts: installed_fonts().await,
    })
}

/// What storing the changes came to.
#[derive(Debug, Clone)]
pub struct Stored {
    /// Why a change was not stored; those before it are.
    pub error: Option<&'static str>,
}

/// Stores `changes`, in order up to the first that fails.
pub async fn store(engine: Engine, db: Db, changes: Changes) -> Stored {
    let error = store_changes(&engine, &db, changes).await.err();
    if let Some(code) = error {
        tracing::warn!(code, "a setting was not stored");
    }
    Stored { error }
}

/// Stores `changes`.
async fn store_changes(engine: &Engine, _db: &Db, changes: Changes) -> Result<(), &'static str> {
    for (key, value) in changes.settings {
        // The keys go through their own command, which only the window may run (RC-100-21).
        if key == KEYMAP_KEY {
            let overrides = value.as_str().unwrap_or_default().to_owned();
            engine
                .dispatch(Command::SetKeymap { overrides })
                .await
                .map_err(|error| code(&error))?;
        } else if is_protected(key) {
            engine
                .set_protected_setting(key, &value)
                .await
                .map_err(|error| code(&error))?;
        } else {
            let command = Command::SetSetting {
                key: key.to_owned(),
                value,
            };
            engine
                .dispatch(command)
                .await
                .map_err(|error| code(&error))?;
        }
    }
    for (table, rows, days) in changes.retention {
        let command = Command::SetRetention(rc_engine::RetentionRequest {
            table,
            max_rows: Some(rows),
            max_age_days: Some(days),
        });
        engine
            .dispatch(command)
            .await
            .map_err(|error| code(&error))?;
    }
    Ok(())
}

/// The stored theme.
pub async fn theme(db: Db) -> ThemeChoice {
    let value = stored_setting(&db, THEME_KEY).await;
    ThemeChoice::from_setting(value.as_ref().and_then(|v| v.as_str()).unwrap_or_default())
}

/// Whether every other row of the lists and tables is tinted; on unless switched off.
pub async fn alternate_rows(db: Db) -> bool {
    stored_bool(&db, ALTERNATE_ROWS_KEY).await
}

/// The installed font families, read off the async workers: the font database is locked.
async fn installed_fonts() -> Vec<fonts::Family> {
    tokio::task::spawn_blocking(fonts::installed)
        .await
        .log_panic("app.installed_fonts")
        .unwrap_or_default()
}

/// The fonts of the lists and the terminal (RC-010-17): each family the settings name
/// when it is installed, the area's default otherwise, at the stored size.
pub async fn fonts(db: Db) -> Fonts {
    let weight = stored_setting(&db, rc_engine::settings::TEXT_WEIGHT_KEY).await;
    let shaping = stored_setting(&db, rc_engine::settings::TEXT_SHAPING_KEY).await;
    let list = chosen(&db, LIST_FONT_KEY, LIST_FONT_SIZE_KEY).await;
    let terminal = chosen(&db, TERMINAL_FONT_KEY, TERMINAL_FONT_SIZE_KEY).await;
    let row_height_padding = stored_setting(&db, ROW_HEIGHT_PADDING_KEY).await;
    let installed: BTreeMap<String, bool> = installed_fonts()
        .await
        .into_iter()
        .map(|family| (family.name, family.mono))
        .collect();
    let is_installed = |name: &str| installed.get(name).copied();
    Fonts {
        typography: crate::theme::typography::Typography::from_settings(
            weight
                .as_ref()
                .and_then(|value| value.as_str())
                .unwrap_or_default(),
            shaping
                .as_ref()
                .and_then(|value| value.as_str())
                .unwrap_or_default(),
        ),
        list: fonts::resolve(
            &list.0,
            list.1,
            fonts::sizes_of(LIST_FONT_SIZE_KEY),
            Fonts::DEFAULT.list,
            &is_installed,
        ),
        terminal: fonts::resolve(
            &terminal.0,
            terminal.1,
            fonts::sizes_of(TERMINAL_FONT_SIZE_KEY),
            Fonts::DEFAULT.terminal,
            &is_installed,
        ),
        names: Names::DEFAULT,
        row_height_padding: row_height_padding
            .as_ref()
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i8,
    }
}

async fn chosen(db: &Db, name_key: &str, size_key: &str) -> (String, i64) {
    let name = stored_setting(db, name_key).await;
    let size = stored_setting(db, size_key).await;
    (
        name.as_ref()
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned(),
        size.as_ref()
            .and_then(|v| v.as_i64())
            .unwrap_or(DEFAULT_FONT_SIZE),
    )
}
