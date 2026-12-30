//! Messages between the hub and a radio proxy; see `docs/json/mqtt/radio-proxy-messages.json` in the
//! `meo` repo.

use serde::{Deserialize, Serialize};
use serde_repr::Serialize_repr;

#[derive(Clone, Copy, Default, Serialize_repr)]
#[repr(u8)]
pub enum Op {
    #[default]
    Join = 1,
    Remove = 2,
    Send = 3,
}

#[derive(Default, Serialize)]
pub struct Request<'a> {
    pub seq: u32,
    pub op: Op,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub addr: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cluster: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

#[derive(Deserialize)]
pub struct Reply {
    pub seq: u32,
    pub ok: bool,
    pub error: Option<u8>,
}

pub enum Event {
    State(State),
    Notification(Notification),
}

#[derive(Deserialize)]
pub struct State {
    pub online: bool,
    #[serde(default)]
    pub radios: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Notification {
    Joined {
        addr: String,
    },
    Left {
        addr: String,
    },
    Message {
        addr: String,
        endpoint: u8,
        cluster: u16,
        #[serde(with = "hex")]
        data: Vec<u8>,
    },
}

pub fn error_message(code: Option<u8>) -> String {
    match code {
        Some(1) => "radio proxy rejected the request as invalid".into(),
        Some(2) => "radio proxy doesn't know the device".into(),
        Some(3) => "device did not confirm receipt".into(),
        Some(4) => "radio proxy is busy or its radio failed".into(),
        Some(code) => format!("radio proxy replied with unknown error {code}"),
        None => "radio proxy replied with an error".into(),
    }
}
