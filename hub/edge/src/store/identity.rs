use rstore::StoreTable;
use rusqlite::types::{Type, Value};
use uuid::Uuid;

/// The only row of the `hub` table.
pub struct Row {
    pub id: Uuid,
    pub last_elm_id: u16,
}

impl StoreTable for Row {
    fn table_name() -> &'static str {
        "hub"
    }

    fn create_sql() -> &'static str {
        "CREATE TABLE IF NOT EXISTS hub (
            id          TEXT PRIMARY KEY,
            last_elm_id INTEGER NOT NULL DEFAULT 0
        );"
    }

    fn table_version() -> &'static str {
        "2"
    }

    fn migration_sql() -> &'static str {
        "ALTER TABLE hub ADD COLUMN last_elm_id INTEGER NOT NULL DEFAULT 0;"
    }

    fn select_all_sql() -> &'static str {
        "SELECT id, last_elm_id FROM hub"
    }

    fn select_filtered_sql(where_clause: &str) -> String {
        format!("SELECT id, last_elm_id FROM hub {where_clause}")
    }

    fn upsert_sql() -> &'static str {
        "INSERT INTO hub (id, last_elm_id) VALUES (?1, ?2) \
         ON CONFLICT(id) DO UPDATE SET last_elm_id = excluded.last_elm_id"
    }

    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        let id: String = row.get(0)?;
        let id = id
            .parse()
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(e)))?;
        Ok(Self {
            id,
            last_elm_id: row.get(1)?,
        })
    }

    fn upsert_params(&self) -> Vec<Value> {
        vec![
            Value::Text(self.id.to_string()),
            Value::Integer(self.last_elm_id.into()),
        ]
    }
}
