//! The Start menu (`start_menu_items.json`, migration 0027, RC-100-86): Total Commander's menu
//! "Start", entries, submenus and separators in the order a person gave them.
//!
//! Every write checks before it writes, as the hotlist does: a parent exists and is a submenu, a
//! submenu never moves into itself or below, nothing nests deeper than [`START_MENU_MAX_DEPTH`],
//! the menu holds at most [`MAX_START_MENU_ITEMS`] rows and a field at most
//! [`crate::MAX_USER_COMMAND_FIELD`] characters. A submenu removed takes its rows with it - the
//! walk that collects them is here, since a JSON file has no `ON DELETE CASCADE`.
//!
//! The table lives in a file beside the database because a person changes it while the program
//! runs ([`crate::JsonStore`]); [`adopt`] copies an older folder's rows out of the database once.
//! An own command's fields are `user_commands.rs`, which this module shares its checks with.

use serde_json::Value;
use sqlx::Row as _;

use crate::{
    Db, JsonStore, Result, timestamp, user_commands,
    user_commands::UserCommandStoreError as SelfError,
};

/// The table's file.
const TABLE: &str = "start_menu_items";

/// The most rows of the Start menu, submenus and separators counted.
pub const MAX_START_MENU_ITEMS: usize = 512;

/// How deep the Start menu nests; the top level is 1.
pub const START_MENU_MAX_DEPTH: usize = 8;

/// The kinds a row may have, the words the old column's `CHECK` named.
const KINDS: [&str; 3] = ["item", "submenu", "separator"];

/// One row of the Start menu to store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartMenuRecord {
    /// `item`, `submenu` or `separator`.
    pub kind: String,
    pub title: String,
    /// An entry's command; empty fields for a submenu or a separator.
    pub fields: user_commands::CommandFields,
}

/// One row of the Start menu as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredStartMenuItem {
    pub id: i64,
    /// The submenu it is in; `None` at the top.
    pub parent_id: Option<i64>,
    /// Its place among its siblings.
    pub position: i64,
    pub record: StartMenuRecord,
}

impl StoredStartMenuItem {
    /// Whether it is a submenu, the only kind that holds rows.
    #[must_use]
    pub fn is_submenu(&self) -> bool {
        self.record.kind == "submenu"
    }
}

/// A row of the file: the record's fields plus its place, under the names the columns had.
#[derive(Debug, Clone)]
struct Row {
    id: i64,
    parent_id: Option<i64>,
    position: i64,
    record: StartMenuRecord,
    created_at: String,
    updated_at: String,
}

impl Row {
    /// The row as the item the caller sees.
    fn item(&self) -> StoredStartMenuItem {
        StoredStartMenuItem {
            id: self.id,
            parent_id: self.parent_id,
            position: self.position,
            record: self.record.clone(),
        }
    }

    /// Whether it is a submenu.
    fn is_submenu(&self) -> bool {
        self.record.kind == "submenu"
    }

    /// The row as the file's value.
    fn value(&self) -> Value {
        let mut row = serde_json::Map::new();
        row.insert("id".to_owned(), Value::from(self.id));
        row.insert(
            "parent_id".to_owned(),
            self.parent_id.map_or(Value::Null, Value::from),
        );
        row.insert("position".to_owned(), Value::from(self.position));
        row.insert("kind".to_owned(), Value::from(self.record.kind.clone()));
        row.insert("title".to_owned(), Value::from(self.record.title.clone()));
        for (key, value) in self.record.fields.parts("command_kind") {
            row.insert(key, value);
        }
        row.insert(
            "created_at".to_owned(),
            Value::from(self.created_at.clone()),
        );
        row.insert(
            "updated_at".to_owned(),
            Value::from(self.updated_at.clone()),
        );
        Value::Object(row)
    }
}

/// The file's value as a row; a row whose fields do not fit reads with the defaults the table
/// gave, so one hand edit does not hide the others.
fn row_of(held: Value) -> Row {
    let fields = user_commands::CommandFields::of(&held, "command_kind");
    Row {
        id: held.get("id").and_then(Value::as_i64).unwrap_or(0),
        parent_id: held.get("parent_id").and_then(Value::as_i64),
        position: held.get("position").and_then(Value::as_i64).unwrap_or(0),
        record: StartMenuRecord {
            kind: user_commands::text(&held, "kind"),
            title: user_commands::text(&held, "title"),
            fields,
        },
        created_at: user_commands::text(&held, "created_at"),
        updated_at: user_commands::text(&held, "updated_at"),
    }
}

impl Db {
    /// Every row, the top level first, each level in its order; the engine builds the tree.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn start_menu(&self) -> user_commands::StoreResult<Vec<StoredStartMenuItem>> {
        Ok(self.menu()?.iter().map(Row::item).collect())
    }

    /// The row `id`.
    ///
    /// # Errors
    ///
    /// [`crate::UserCommandStoreError::NotFound`], or the file does not read.
    pub async fn start_menu_item(
        &self,
        id: i64,
    ) -> user_commands::StoreResult<StoredStartMenuItem> {
        Ok(found(&self.menu()?, id)?.item())
    }

    /// Adds a row after the last one of `parent` (the top when `None`).
    ///
    /// # Errors
    ///
    /// The menu full, the parent missing or no submenu, nesting too deep, a field too long, or the
    /// write fails; nothing is stored.
    pub async fn add_start_menu_item(
        &self,
        parent: Option<i64>,
        record: &StartMenuRecord,
    ) -> user_commands::StoreResult<StoredStartMenuItem> {
        check_record(record)?;
        let rows = self.menu()?;
        if rows.len() >= MAX_START_MENU_ITEMS {
            return Err(SelfError::TooMany {
                max: MAX_START_MENU_ITEMS,
            });
        }
        if depth_below(&rows, parent)? + 1 > START_MENU_MAX_DEPTH {
            return Err(SelfError::TooDeep {
                max: START_MENU_MAX_DEPTH,
            });
        }
        let position = siblings(&rows, parent)
            .iter()
            .map(|row| row.position + 1)
            .max()
            .unwrap_or(0);
        let now = timestamp::now_iso8601();
        let added = Row {
            // 0 names nothing: the store gives it the id after the last row it holds.
            id: 0,
            parent_id: parent,
            position,
            record: record.clone(),
            created_at: now.clone(),
            updated_at: now,
        };
        // The store answers the row with its id filled in.
        let stored = self.json_store().put(TABLE, added.value())?;
        Ok(row_of(stored).item())
    }

    /// Replaces the kind, title and command of the row `id`; its place stays.
    ///
    /// # Errors
    ///
    /// The row missing, a submenu with rows made another kind, a field too long, or the write
    /// fails; nothing changes.
    pub async fn update_start_menu_item(
        &self,
        id: i64,
        record: &StartMenuRecord,
    ) -> user_commands::StoreResult<StoredStartMenuItem> {
        check_record(record)?;
        let mut rows = self.menu()?;
        let current = found(&rows, id)?.clone();
        if current.is_submenu()
            && record.kind != "submenu"
            && rows.iter().any(|row| row.parent_id == Some(id))
        {
            return Err(SelfError::NotEmpty { id });
        }
        let updated = Row {
            record: record.clone(),
            updated_at: timestamp::now_iso8601(),
            ..current
        };
        replace(&mut rows, &updated);
        self.write_menu(&rows)?;
        Ok(updated.item())
    }

    /// Moves a row, a submenu with everything in it, into `parent` (the top when `None`) at
    /// `position` among its rows, or after the last; the rows there are numbered anew.
    ///
    /// # Errors
    ///
    /// A row missing, the parent no submenu, a submenu into itself or below, nesting too deep, or
    /// the write fails; the order stays as it was.
    pub async fn move_start_menu_item(
        &self,
        id: i64,
        parent: Option<i64>,
        position: Option<usize>,
    ) -> user_commands::StoreResult<StoredStartMenuItem> {
        let mut rows = self.menu()?;
        found(&rows, id)?;
        let above = path_to_top(&rows, parent)?;
        if above.contains(&id) {
            return Err(SelfError::Cycle);
        }
        if above.len() + subtree_height(&rows, id)? > START_MENU_MAX_DEPTH {
            return Err(SelfError::TooDeep {
                max: START_MENU_MAX_DEPTH,
            });
        }
        let mut siblings: Vec<i64> = rows
            .iter()
            .filter(|row| row.parent_id == parent && row.id != id)
            .map(|row| row.id)
            .collect();
        let at = position.unwrap_or(siblings.len()).min(siblings.len());
        siblings.insert(at, id);
        let now = timestamp::now_iso8601();
        for (order, sibling) in siblings.iter().enumerate() {
            if let Some(row) = rows.iter_mut().find(|row| row.id == *sibling) {
                row.parent_id = parent;
                row.position = i64::try_from(order).unwrap_or(i64::MAX);
                row.updated_at = now.clone();
            }
        }
        self.write_menu(&rows)?;
        Ok(found(&rows, id)?.item())
    }

    /// Removes a row; a submenu goes with everything in it. The rows removed, the row itself
    /// counted.
    ///
    /// # Errors
    ///
    /// The row missing, or the write fails.
    pub async fn delete_start_menu_item(&self, id: i64) -> user_commands::StoreResult<u64> {
        let rows = self.menu()?;
        found(&rows, id)?;
        let gone = subtree(&rows, id);
        self.json_store().remove_where(TABLE, |row| {
            row.get("id")
                .and_then(Value::as_i64)
                .is_some_and(|held| gone.contains(&held))
        })?;
        Ok(u64::try_from(gone.len()).unwrap_or(0))
    }

    /// The rows as the file holds them, in the order the menu shows them.
    fn menu(&self) -> user_commands::StoreResult<Vec<Row>> {
        let mut rows: Vec<Row> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .map(row_of)
            .collect();
        rows.sort_by_key(|row| (row.parent_id.unwrap_or(0), row.position, row.id));
        Ok(rows)
    }

    /// The whole menu, written in one piece: what a move of a row among its siblings needs.
    fn write_menu(&self, rows: &[Row]) -> user_commands::StoreResult<()> {
        let held = rows.iter().map(Row::value).collect();
        self.json_store().replace_all(TABLE, held)?;
        Ok(())
    }
}

/// Refuses a row whose fields are too long or whose kind the table does not know.
fn check_record(record: &StartMenuRecord) -> user_commands::StoreResult<()> {
    user_commands::check_field("title", &record.title)?;
    user_commands::check_fields(&record.fields)?;
    user_commands::check_words(TABLE, &record.kind, &KINDS, "kind")?;
    user_commands::check_words(
        TABLE,
        &record.fields.kind,
        &user_commands::COMMAND_KINDS,
        "command_kind",
    )?;
    user_commands::check_words(TABLE, &record.fields.show, &user_commands::SHOWS, "show")
}

/// The row `id`; [`crate::UserCommandStoreError::NotFound`] when the file has none.
fn found(rows: &[Row], id: i64) -> user_commands::StoreResult<&Row> {
    rows.iter()
        .find(|row| row.id == id)
        .ok_or(SelfError::NotFound { id })
}

/// Puts `updated` in place of the row of its id.
fn replace(rows: &mut [Row], updated: &Row) {
    if let Some(row) = rows.iter_mut().find(|row| row.id == updated.id) {
        *row = updated.clone();
    }
}

/// The rows of `parent`, in their order.
fn siblings(rows: &[Row], parent: Option<i64>) -> Vec<&Row> {
    rows.iter().filter(|row| row.parent_id == parent).collect()
}

/// The submenu `parent` and the submenus above it, nearest first; empty for the top. The parent
/// must be a submenu. The walk stops after twice the depth the menu takes, so rows hand-edited
/// into a loop cannot hang it.
fn path_to_top(rows: &[Row], parent: Option<i64>) -> user_commands::StoreResult<Vec<i64>> {
    let Some(parent) = parent else {
        return Ok(Vec::new());
    };
    if !found(rows, parent)?.is_submenu() {
        return Err(SelfError::NotASubmenu { id: parent });
    }
    let limit = START_MENU_MAX_DEPTH * 2;
    let mut above = Vec::with_capacity(limit);
    let mut next = Some(parent);
    while let Some(id) = next {
        if above.len() >= limit {
            break;
        }
        above.push(id);
        next = found(rows, id)?.parent_id;
    }
    Ok(above)
}

/// How many levels lie above a row added to `parent`.
fn depth_below(rows: &[Row], parent: Option<i64>) -> user_commands::StoreResult<usize> {
    Ok(path_to_top(rows, parent)?.len())
}

/// The levels of `id`'s subtree, itself counted: 1 for an entry, a separator or an empty submenu.
fn subtree_height(rows: &[Row], id: i64) -> user_commands::StoreResult<usize> {
    let mut height = 1;
    let mut frontier = vec![id];
    for _ in 0..START_MENU_MAX_DEPTH * 2 {
        let below: Vec<i64> = rows
            .iter()
            .filter(|row| {
                row.parent_id
                    .is_some_and(|parent| frontier.contains(&parent))
            })
            .map(|row| row.id)
            .collect();
        if below.is_empty() {
            break;
        }
        frontier = below;
        height += 1;
    }
    Ok(height)
}

/// `id` and every row below it, breadth first, at most as many levels as a looped file could
/// produce.
fn subtree(rows: &[Row], id: i64) -> Vec<i64> {
    let mut gone = vec![id];
    let mut frontier = vec![id];
    for _ in 0..START_MENU_MAX_DEPTH * 2 {
        frontier = rows
            .iter()
            .filter(|row| {
                row.parent_id
                    .is_some_and(|parent| frontier.contains(&parent))
            })
            .map(|row| row.id)
            .collect();
        gone.extend(&frontier);
    }
    gone
}

/// Copies the menu out of an older build's database, when its file is not there.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, parent_id, position, kind, title, command_kind, command, params, folder, \
             show, elevated, created_at, updated_at FROM start_menu_items ORDER BY id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .map(|row| {
                let held = Row {
                    id: row.try_get("id").unwrap_or(0),
                    parent_id: row.try_get("parent_id").unwrap_or(None),
                    position: row.try_get("position").unwrap_or(0),
                    record: StartMenuRecord {
                        kind: row.try_get("kind").unwrap_or_default(),
                        title: row.try_get("title").unwrap_or_default(),
                        fields: user_commands::CommandFields {
                            kind: row.try_get("command_kind").unwrap_or_default(),
                            command: row.try_get("command").unwrap_or_default(),
                            params: row.try_get("params").unwrap_or_default(),
                            folder: row.try_get("folder").unwrap_or_default(),
                            show: row.try_get("show").unwrap_or_else(|_| "normal".to_owned()),
                            elevated: row.try_get::<i64, _>("elevated").unwrap_or(0) != 0,
                        },
                    },
                    created_at: row.try_get("created_at").unwrap_or_default(),
                    updated_at: row.try_get("updated_at").unwrap_or_default(),
                };
                held.value()
            })
            .collect();
        store.adopt(TABLE, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "start_menu_tests.rs"]
mod tests;
