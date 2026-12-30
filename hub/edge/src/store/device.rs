use hub::entity::{Device, DeviceInfo, DeviceSource};
use rstore::StoreTable;
use rusqlite::types::{Type, Value};

/// A [`Device`] as a row of the `devices` table.
pub struct Row(pub Device);

// One migration serves all older versions, and version 1 stored caps, which have no props or acts
// equivalent; those devices re-provision.
macro_rules! create_sql {
    () => {
        r"
        CREATE TABLE IF NOT EXISTS devices (
            elm_id         INTEGER PRIMARY KEY,
            name           TEXT,
            desc           TEXT,
            source         TEXT NOT NULL,
            transport_type INTEGER NOT NULL,
            mac_addr       TEXT,
            manufacturer   TEXT,
            model          TEXT,
            fw_version     TEXT NOT NULL,
            props          TEXT NOT NULL,
            acts           TEXT NOT NULL
        );
        "
    };
}

const SELECT_ALL: &str = "SELECT elm_id, name, desc, source, transport_type, mac_addr, \
                          manufacturer, model, fw_version, props, acts FROM devices";

impl StoreTable for Row {
    fn table_name() -> &'static str {
        "devices"
    }

    fn create_sql() -> &'static str {
        create_sql!()
    }

    fn table_version() -> &'static str {
        "4"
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
        "INSERT INTO devices (elm_id, name, desc, source, transport_type, mac_addr, \
         manufacturer, model, fw_version, props, acts) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
         ON CONFLICT(elm_id) DO UPDATE SET name = excluded.name, desc = excluded.desc, \
         source = excluded.source, transport_type = excluded.transport_type, \
         mac_addr = excluded.mac_addr, manufacturer = excluded.manufacturer, model = excluded.model, \
         fw_version = excluded.fw_version, props = excluded.props, acts = excluded.acts"
    }

    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        let props: String = row.get(9)?;
        let acts: String = row.get(10)?;
        let source: String = row.get(3)?;
        let transport_type: i64 = row.get(4)?;
        Ok(Self(Device {
            elm_id: row.get(0)?,
            name: row.get(1)?,
            desc: row.get(2)?,
            source: from_json(3, Type::Text, source.into())?,
            transport_type: from_json(4, Type::Integer, transport_type.into())?,
            info: DeviceInfo {
                mac_addr: row.get(5)?,
                manufacturer: row.get(6)?,
                model: row.get(7)?,
                fw_version: row.get(8)?,
                props: serde_json::from_str(&props).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(9, Type::Text, Box::new(e))
                })?,
                acts: serde_json::from_str(&acts).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(10, Type::Text, Box::new(e))
                })?,
            },
        }))
    }

    fn upsert_params(&self) -> Vec<Value> {
        let device = &self.0;
        vec![
            Value::Integer(device.elm_id.into()),
            device.name.clone().map_or(Value::Null, Value::Text),
            device.desc.clone().map_or(Value::Null, Value::Text),
            source_value(device.source),
            Value::Integer(i64::from(device.transport_type as u8)),
            device
                .info
                .mac_addr
                .clone()
                .map_or(Value::Null, Value::Text),
            device
                .info
                .manufacturer
                .clone()
                .map_or(Value::Null, Value::Text),
            device.info.model.clone().map_or(Value::Null, Value::Text),
            Value::Text(device.info.fw_version.clone()),
            Value::Text(serde_json::to_string(&device.info.props).unwrap_or_default()),
            Value::Text(serde_json::to_string(&device.info.acts).unwrap_or_default()),
        ]
    }
}

// Enums are stored in their serde form (source as text, transport as its spec number),
// so the database matches the wire format.
fn source_value(source: DeviceSource) -> Value {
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
