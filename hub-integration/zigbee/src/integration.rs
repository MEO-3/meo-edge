mod input;

use std::sync::Arc;

use futures_util::future::BoxFuture;
use hub::addon::{Action, Addon, Manifest};
use hub::{HubContext, Integration};
use serde_json::Value;

use crate::Result;
use crate::devices::Devices;
use crate::notifier::Notifier;
use crate::protocol::Client;
use crate::provision::Provisioner;
use crate::proxy::{Notification, Proxies, Target};
use input::{JoinInput, RemoveInput};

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

/// Zigbee devices, reached through the hub's radio proxies.
pub struct Zigbee {
    proxies: Arc<Proxies>,
    devices: Devices,
    provisioner: Arc<Provisioner>,
    notifier: Notifier,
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
        let proxies = Arc::new(Proxies::new(ctx.info.id, mqtt));
        let client = Arc::new(Client::new(proxies.clone()));
        let devices = Devices::new(ctx.devices.clone());
        Ok(Self {
            provisioner: Arc::new(Provisioner::new(
                devices.clone(),
                proxies.clone(),
                client.clone(),
            )),
            notifier: Notifier::new(ctx.devices.clone(), client),
            proxies,
            devices,
        })
    }

    async fn remove(&self, elm_id: u16) -> Result<()> {
        let addr = self.devices.remove(elm_id).await?;
        self.proxies.remove_device(&addr).await;
        Ok(())
    }

    async fn handle(&self, proxy_id: u16, notification: Notification) -> Result<()> {
        match notification {
            Notification::Joined { addr } => self.provisioner.handle_joined(proxy_id, addr).await,
            Notification::Left { addr } => {
                tracing::info!("{addr} left the network of proxy {proxy_id}");
                Ok(())
            }
            Notification::Message {
                addr,
                endpoint,
                cluster,
                data,
            } => {
                let Some(device) = self.devices.find(&addr).await? else {
                    return Ok(());
                };
                if device.info.model.is_none() {
                    // A battery device can answer only just after it sent something.
                    self.provisioner.start_setup(proxy_id, addr);
                    return Ok(());
                }
                let source = Target {
                    proxy_id,
                    addr: &addr,
                    endpoint,
                    cluster,
                };
                self.notifier.handle(&device, source, &data).await
            }
        }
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
                    self.provisioner.set_joining(input.duration).await?;
                }
                "remove" => {
                    let input: RemoveInput = serde_json::from_value(input)?;
                    self.remove(input.elm_id).await?;
                }
                other => return Err(format!("zigbee has no action {other}").into()),
            }
            Ok(Value::Null)
        })
    }
}

impl Integration for Zigbee {
    fn run(&self) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(async move {
            let mut messages = self.proxies.subscribe();
            loop {
                let (proxy_id, notification) = self.proxies.next(&mut messages).await?;
                if let Err(error) = self.handle(proxy_id, notification).await {
                    tracing::error!("cannot handle a message of proxy {proxy_id}: {error}");
                }
            }
        })
    }
}
