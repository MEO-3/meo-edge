use hub::define::Source;
use hub::entity::{Device, DeviceInfo};
use rstore::StoreTable;
use rusqlite::types::{Type, Value};

/// A [`Device`] as a row of the `devices` table.
pub struct Row(pub Device);

// Version 1 stored caps, which have no props or acts equivalent; those devices re-provision.
macro_rules! create_sql {
    () => {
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
            props          TEXT NOT NULL,
            acts           TEXT NOT NULL
        );
        "
    };
}

const SELECT_ALL: &str = "SELECT dev_id, name, desc, source, transport_type, mac_addr, model, \
                          fw_version, props, acts FROM devices";

impl StoreTable for Row {
    fn table_name() -> &'static str {
        "devices"
    }

    fn create_sql() -> &'static str {
        create_sql!()
    }

    fn table_version() -> &'static str {
        "2"
    }

    fn migration_sql() -> &'static str {
        concat!("DROP TABLE devices;", create_sql!())
    }

    fn select_all_sql() -> &'static str {
        SELECT_ALL
    }

    fn select_filtered_sql(where_clause: &str) -> String {
        format!("{SELECT_ALL} {where_clause}")
    }

    fn upsert_sql() -> &'static str {
        "INSERT INTO devices (dev_id, name, desc, source, transport_type, mac_addr, model, \
         fw_version, props, acts) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
         ON CONFLICT(dev_id) DO UPDATE SET name = excluded.name, desc = excluded.desc, \
         source = excluded.source, transport_type = excluded.transport_type, \
         mac_addr = excluded.mac_addr, model = excluded.model, \
         fw_version = excluded.fw_version, props = excluded.props, acts = excluded.acts"
    }

    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        let dev_id: String = row.get(0)?;
        let props: String = row.get(8)?;
        let acts: String = row.get(9)?;
        let source: String = row.get(3)?;
        let transport_type: i64 = row.get(4)?;
        Ok(Self(Device {
            dev_id: dev_id.parse().map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(e))
            })?,
            name: row.get(1)?,
            desc: row.get(2)?,
            source: from_json(3, Type::Text, source.into())?,
            transport_type: from_json(4, Type::Integer, transport_type.into())?,
            info: DeviceInfo {
                mac_addr: row.get(5)?,
                model: row.get(6)?,
                fw_version: row.get(7)?,
                props: serde_json::from_str(&props).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(8, Type::Text, Box::new(e))
                })?,
                acts: serde_json::from_str(&acts).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(9, Type::Text, Box::new(e))
                })?,
            },
        }))
    }

    fn upsert_params(&self) -> Vec<Value> {
        let device = &self.0;
        vec![
            Value::Text(device.dev_id.to_string()),
            device.name.clone().map_or(Value::Null, Value::Text),
            device.desc.clone().map_or(Value::Null, Value::Text),
            source_value(device.source),
            Value::Integer(i64::from(device.transport_type as u8)),
            device
                .info
                .mac_addr
                .clone()
                .map_or(Value::Null, Value::Text),
            Value::Text(device.info.model.clone()),
            Value::Text(device.info.fw_version.clone()),
            Value::Text(serde_json::to_string(&device.info.props).unwrap_or_default()),
            Value::Text(serde_json::to_string(&device.info.acts).unwrap_or_default()),
        ]
    }
}

// Enums are stored in their serde form (source as text, transport as its spec number),
// so the database matches the wire format.
fn source_value(source: Source) -> Value {
    match serde_json::to_value(source) {
        Ok(serde_json::Value::String(s)) => Value::Text(s),
        _ => Value::Null,
    }
}

fn from_json<T: serde::de::DeserializeOwned>(
    column: usize,
    kind: Type,
    value: serde_json::Value,
) -> rusqlite::Result<T> {
    serde_json::from_value(value)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(column, kind, Box::new(e)))
}
