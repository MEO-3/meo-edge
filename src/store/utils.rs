use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, Value, ValueRef};

use crate::define::{Source, Transport};

// Enums are stored in their serde form (source as text, transport as its spec number),
// so the database matches the wire format.
impl From<Source> for Value {
    fn from(source: Source) -> Self {
        match serde_json::to_value(source) {
            Ok(serde_json::Value::String(s)) => Value::Text(s),
            _ => Value::Null,
        }
    }
}

impl FromSql for Source {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        serde_json::from_value(value.as_str()?.into()).map_err(|e| FromSqlError::Other(Box::new(e)))
    }
}

impl From<Transport> for Value {
    fn from(transport: Transport) -> Self {
        Value::Integer(i64::from(transport as u8))
    }
}

impl FromSql for Transport {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        serde_json::from_value(value.as_i64()?.into()).map_err(|e| FromSqlError::Other(Box::new(e)))
    }
}
