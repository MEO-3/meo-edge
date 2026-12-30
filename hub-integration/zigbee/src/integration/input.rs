//! JSON inputs of the integration's actions.

use serde::Deserialize;

#[derive(Deserialize)]
pub struct JoinInput {
    pub duration: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveInput {
    pub elm_id: u16,
}
