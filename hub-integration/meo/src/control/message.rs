//! Messages between the edge and a device; see `docs/json/mqtt/device-messages.json` in the `meo` repo.

use serde::{Deserialize, Serialize};
use serde_repr::Serialize_repr;
use uuid::Uuid;

#[derive(Clone, Copy, Serialize_repr)]
#[repr(u8)]
pub enum Op {
    Read = 1,
    Write = 2,
    Invoke = 3,
}

#[derive(Serialize)]
pub struct Request {
    pub seq: u32,
    pub op: Op,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prop: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<i16>,
}

#[derive(Deserialize)]
pub struct Response {
    pub seq: u32,
    pub ok: bool,
    pub value: Option<i16>,
    pub error: Option<u8>,
}

pub fn request_topic(dev_id: Uuid) -> String {
    format!("meo/v1/device/{dev_id}/req")
}

pub fn response_topic(dev_id: Uuid) -> String {
    format!("meo/v1/device/{dev_id}/res")
}

/// What a device's error code means.
pub fn error_message(code: Option<u8>) -> String {
    match code {
        Some(1) => "device rejected the request as invalid".into(),
        Some(2) => "device has no prop or act at this index".into(),
        Some(3) => "device failed to handle the request".into(),
        Some(4) => "prop does not support this operation".into(),
        Some(code) => format!("device replied with unknown error {code}"),
        None => "device replied with an error".into(),
    }
}
