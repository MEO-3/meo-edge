use rstore::StoreTable;
use rusqlite::types::{Type, Value};
use uuid::Uuid;

pub struct Node {
    pub id: Uuid,
    pub name: String,
    pub enabled: bool,
}

impl StoreTable for Node {
    fn table_name() -> &'static str {
        "nodes"
    }

    fn create_sql() -> &'static str {
        "CREATE TABLE IF NOT EXISTS nodes (
            id      TEXT PRIMARY KEY,
            name    TEXT NOT NULL,
            enabled INTEGER NOT NULL
        );"
    }

    fn table_version() -> &'static str {
        "1"
    }

    fn migration_sql() -> &'static str {
        ""
    }

    fn select_all_sql() -> &'static str {
        "SELECT id, name, enabled FROM nodes"
    }

    fn select_filtered_sql(where_clause: &str) -> String {
        format!("SELECT id, name, enabled FROM nodes {where_clause}")
    }

    fn upsert_sql() -> &'static str {
        "INSERT INTO nodes (id, name, enabled) VALUES (?1, ?2, ?3) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, enabled = excluded.enabled"
    }

    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        let id: String = row.get(0)?;
        Ok(Self {
            id: id.parse().map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(e))
            })?,
            name: row.get(1)?,
            enabled: row.get(2)?,
        })
    }

    fn upsert_params(&self) -> Vec<Value> {
        vec![
            Value::Text(self.id.to_string()),
            Value::Text(self.name.clone()),
            Value::Integer(self.enabled.into()),
        ]
    }
}
