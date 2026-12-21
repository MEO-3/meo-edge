use futures_util::future::BoxFuture;
use hub::Context;
use hub::Integration;
use hub::addon::{Action, Addon, Manifest};
use serde::Deserialize;
use serde_json::Value;

use crate::define::ProvisionMethod;
use crate::provision::{Provisioner, WifiCredentials};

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
    ],
};

/// MEO devices, as an integration of the hub.
pub struct Meo {
    provisioner: Provisioner,
}

impl Meo {
    #[must_use]
    pub fn new(ctx: &Context) -> Self {
        Self {
            provisioner: Provisioner::new(ctx.devices.clone(), ctx.ble.clone()),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProvisionInput {
    method: ProvisionMethod,
    addr: String,
    #[serde(flatten)]
    credentials: WifiCredentials,
}

#[derive(Deserialize)]
struct SessionInput {
    addr: String,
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
                other => return Err(format!("meo has no action {other}").into()),
            };
            Ok(output)
        })
    }
}

impl Integration for Meo {
    // Nothing runs in the background yet; provisioning happens inside actions.
    fn run(&self) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(async { Ok(()) })
    }
}
