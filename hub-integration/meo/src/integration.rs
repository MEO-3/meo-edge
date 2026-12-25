mod input;

use futures_util::future::BoxFuture;
use hub::addon::{Action, Addon, Manifest};
use hub::{HubContext, Integration};

use serde_json::{Value, json};

use crate::control::Controller;
use crate::provision::Provisioner;
use input::{InvokeInput, ProvisionInput, ReadInput, SessionInput, WriteInput};

const MANIFEST: Manifest = Manifest {
    id: "meo",
    actions: &[
        Action {
            name: "scan",
            description: "Scans for MEO devices waiting to be provisioned.",
        },
        Action {
            name: "provision",
            description: "Provisions a device onto a Wi-Fi network and saves it.",
        },
        Action {
            name: "session",
            description: "The latest provisioning session for a device address.",
        },
        Action {
            name: "read",
            description: "Reads the raw value of a device's prop.",
        },
        Action {
            name: "write",
            description: "Writes a raw value to a device's prop.",
        },
        Action {
            name: "invoke",
            description: "Runs a device's act, with an optional argument.",
        },
    ],
};

/// MEO devices, as an integration of the hub.
pub struct Meo {
    provisioner: Provisioner,
    controller: Controller,
}

impl Meo {
    #[must_use]
    pub fn new(ctx: &HubContext) -> Self {
        Self {
            provisioner: Provisioner::new(ctx.devices.clone(), ctx.ble.clone()),
            controller: Controller::new(ctx.devices.clone(), ctx.mqtt.clone()),
        }
    }
}

impl Addon for Meo {
    fn manifest(&self) -> &Manifest {
        &MANIFEST
    }

    fn call<'a>(&'a self, action: &'a str, input: Value) -> BoxFuture<'a, hub::Result<Value>> {
        Box::pin(async move {
            let output = match action {
                "scan" => serde_json::to_value(self.provisioner.scan().await?)?,
                "provision" => {
                    let input: ProvisionInput = serde_json::from_value(input)?;
                    let device = self
                        .provisioner
                        .provision(input.method, &input.addr, &input.credentials)
                        .await?;
                    serde_json::to_value(device)?
                }
                "session" => {
                    let input: SessionInput = serde_json::from_value(input)?;
                    serde_json::to_value(self.provisioner.session(&input.addr))?
                }
                "read" => {
                    let input: ReadInput = serde_json::from_value(input)?;
                    let value = self.controller.read(input.dev_id, input.prop).await?;
                    json!({ "value": value })
                }
                "write" => {
                    let input: WriteInput = serde_json::from_value(input)?;
                    let value = self
                        .controller
                        .write(input.dev_id, input.prop, input.value)
                        .await?;
                    json!({ "value": value })
                }
                "invoke" => {
                    let input: InvokeInput = serde_json::from_value(input)?;
                    self.controller
                        .invoke(input.dev_id, input.act, input.value)
                        .await?;
                    Value::Null
                }
                other => return Err(format!("meo has no action {other}").into()),
            };
            Ok(output)
        })
    }
}

impl Integration for Meo {
    // Nothing runs in the background yet; provisioning and control happen inside actions.
    fn run(&self) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(async { Ok(()) })
    }
}
