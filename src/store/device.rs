use rusqlite::Row;
use rusqlite::types::{Type, Value};

use crate::entity::{Device, DeviceInfo};
use crate::store::StoreTable;

const SELECT_ALL: &str = "SELECT dev_id, name, desc, source, transport_type, mac_addr, model, \
                          fw_version, caps FROM devices";

impl StoreTable for Device {
    fn table_name() -> &'static str {
        "devices"
    }

    fn create_sql() -> &'static str {
        r"
        CREATE TABLE IF NOT EXISTS devices (
            dev_id         TEXT PRIMARY KEY,
            name           TEXT,
            desc           TEXT,
            source         TEXT NOT NULL,
            transport_type INTEGER NOT NULL,
            mac_addr       TEXT,
            model          TEXT NOT NULL,
            fw_version     TEXT NOT NULL,
            caps           TEXT NOT NULL
        );
        "
    }

    fn table_version() -> &'static str {
        "1"
    }

    fn migration_sql() -> &'static str {
        ""
    }

    fn select_all_sql() -> &'static str {
        SELECT_ALL
    }

    fn select_filtered_sql(where_clause: &str) -> String {
        format!("{SELECT_ALL} {where_clause}")
    }

    fn upsert_sql() -> &'static str {
        "INSERT INTO devices (dev_id, name, desc, source, transport_type, mac_addr, model, \
         fw_version, caps) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
         ON CONFLICT(dev_id) DO UPDATE SET name = excluded.name, desc = excluded.desc, \
         source = excluded.source, transport_type = excluded.transport_type, \
         mac_addr = excluded.mac_addr, model = excluded.model, \
         fw_version = excluded.fw_version, caps = excluded.caps"
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let dev_id: String = row.get(0)?;
        let caps: String = row.get(8)?;
        Ok(Self {
            dev_id: dev_id.parse().map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(e))
            })?,
            name: row.get(1)?,
            desc: row.get(2)?,
            source: row.get(3)?,
            transport_type: row.get(4)?,
            info: DeviceInfo {
                mac_addr: row.get(5)?,
                model: row.get(6)?,
                fw_version: row.get(7)?,
                caps: serde_json::from_str(&caps).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(8, Type::Text, Box::new(e))
                })?,
            },
        })
    }

    fn upsert_params(&self) -> Vec<Value> {
        vec![
            Value::Text(self.dev_id.to_string()),
            self.name.clone().map_or(Value::Null, Value::Text),
            self.desc.clone().map_or(Value::Null, Value::Text),
            Value::from(self.source),
            Value::from(self.transport_type),
            self.info.mac_addr.clone().map_or(Value::Null, Value::Text),
            Value::Text(self.info.model.clone()),
            Value::Text(self.info.fw_version.clone()),
            Value::Text(serde_json::to_string(&self.info.caps).unwrap_or_default()),
        ]
    }
}
