//! JSON inputs of the integration's actions.

use serde::Deserialize;
use uuid::Uuid;

use crate::entity::ProvisionMethod;
use crate::provision::WifiCredentials;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvisionInput {
    pub method: ProvisionMethod,
    pub addr: String,
    #[serde(flatten)]
    pub credentials: WifiCredentials,
}

#[derive(Deserialize)]
pub struct SessionInput {
    pub addr: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadInput {
    pub dev_id: Uuid,
    pub prop: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteInput {
    pub dev_id: Uuid,
    pub prop: u8,
    pub value: i16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvokeInput {
    pub dev_id: Uuid,
    pub act: u8,
    pub value: Option<i16>,
}
