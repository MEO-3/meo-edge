use std::sync::Arc;

use futures_util::future::BoxFuture;
use hub::addon::{Action, Addon, Manifest};
use hub::{HubContext, Integration};
use serde::Deserialize;
use serde_json::Value;

use crate::Result;
use crate::manager::Manager;
use crate::proxy::Proxies;

const MANIFEST: Manifest = Manifest {
    id: "zigbee",
    actions: &[
        Action {
            name: "join",
            description: "Lets new devices join for a number of seconds; 0 stops it.",
        },
        Action {
            name: "remove",
            description: "Removes a device from the hub and from its Zigbee network.",
        },
    ],
};

#[derive(Deserialize)]
struct JoinInput {
    duration: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoveInput {
    elm_id: u16,
}

/// Zigbee devices, reached through the hub's radio proxies.
pub struct Zigbee {
    manager: Arc<Manager>,
}

impl Zigbee {
    /// # Errors
    ///
    /// Returns an error if `ctx` has no MQTT.
    pub fn new(ctx: &HubContext) -> Result<Self> {
        let mqtt = ctx
            .mqtt
            .clone()
            .ok_or("MQTT is not available on this hub")?;
        let proxies = Proxies::new(ctx.info.id, mqtt);
        Ok(Self {
            manager: Arc::new(Manager::new(ctx.devices.clone(), proxies)),
        })
    }
}

impl Addon for Zigbee {
    fn manifest(&self) -> &Manifest {
        &MANIFEST
    }

    fn call<'a>(&'a self, action: &'a str, input: Value) -> BoxFuture<'a, hub::Result<Value>> {
        Box::pin(async move {
            match action {
                "join" => {
                    let input: JoinInput = serde_json::from_value(input)?;
                    self.manager.join(input.duration).await?;
                }
                "remove" => {
                    let input: RemoveInput = serde_json::from_value(input)?;
                    self.manager.remove(input.elm_id).await?;
                }
                other => return Err(format!("zigbee has no action {other}").into()),
            }
            Ok(Value::Null)
        })
    }
}

impl Integration for Zigbee {
    fn run(&self) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(self.manager.run())
    }
}
