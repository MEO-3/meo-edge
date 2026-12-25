use rstore::StoreTable;
use rusqlite::types::{Type, Value};
use uuid::Uuid;

/// The hub's id as the only row of the `hub` table.
pub struct Row(pub Uuid);

impl StoreTable for Row {
    fn table_name() -> &'static str {
        "hub"
    }

    fn create_sql() -> &'static str {
        "CREATE TABLE IF NOT EXISTS hub (id TEXT PRIMARY KEY);"
    }

    fn table_version() -> &'static str {
        "1"
    }

    fn migration_sql() -> &'static str {
        ""
    }

    fn select_all_sql() -> &'static str {
        "SELECT id FROM hub"
    }

    fn select_filtered_sql(where_clause: &str) -> String {
        format!("SELECT id FROM hub {where_clause}")
    }

    fn upsert_sql() -> &'static str {
        "INSERT INTO hub (id) VALUES (?1) ON CONFLICT(id) DO NOTHING"
    }

    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        let id: String = row.get(0)?;
        let id = id
            .parse()
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(e)))?;
        Ok(Self(id))
    }

    fn upsert_params(&self) -> Vec<Value> {
        vec![Value::Text(self.0.to_string())]
    }
}
