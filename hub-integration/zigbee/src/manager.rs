mod presses;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::join_all;
use hub::entity::{Device, DeviceInfo, DeviceSource, DeviceTransport, PropType};
use hub::service::DeviceService;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;

use crate::proxy::{Event, Notification, Proxies, Target};
use crate::{Result, model, zcl};
use presses::{Press, RecentPresses};

const MAX_JOIN_SECONDS: u8 = 254;

const BASIC: u16 = 0;
const MANUFACTURER: u16 = 4;
const MODEL: u16 = 5;
// Zigbee2MQTT reads exactly this list, in this order, to make Tuya devices start reporting.
const TUYA_FIRST_READ: [u16; 6] = [MANUFACTURER, 0, 1, MODEL, 7, 0xfffe];

pub struct Manager {
    devices: DeviceService,
    proxies: Proxies,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    online_proxies: HashSet<u16>,
    joining_until: Option<Instant>,
    running_setups: HashSet<String>,
    finished_setups: HashSet<String>,
}

impl State {
    fn is_joining(&self) -> bool {
        self.joining_until.is_some_and(|end| Instant::now() < end)
    }
}

impl Manager {
    pub fn new(devices: DeviceService, proxies: Proxies) -> Self {
        Self {
            devices,
            proxies,
            state: Mutex::default(),
        }
    }

    pub async fn join(&self, duration: u8) -> Result<()> {
        if duration > MAX_JOIN_SECONDS {
            return Err(format!("duration must be at most {MAX_JOIN_SECONDS}").into());
        }
        let is_opening = duration > 0;
        let online: Vec<u16> = {
            let mut state = self.state();
            state.joining_until =
                is_opening.then(|| Instant::now() + Duration::from_secs(duration.into()));
            state.finished_setups.clear();
            state.online_proxies.iter().copied().collect()
        };
        let replies = online.iter().map(|&proxy_id| async move {
            let reply = self.proxies.join(proxy_id, duration).await;
            reply
                .inspect_err(|error| tracing::warn!("cannot set joining on {proxy_id}: {error}"))
                .is_ok()
        });
        let is_accepted = join_all(replies).await.contains(&true);
        if is_opening && !is_accepted {
            self.state().joining_until = None;
            return Err("no Zigbee radio proxy could open joining".into());
        }
        Ok(())
    }

    pub async fn remove(&self, elm_id: u16) -> Result<()> {
        let addr = self
            .devices
            .get(elm_id)
            .await?
            .filter(|device| device.source == DeviceSource::Zigbee)
            .and_then(|device| device.info.mac_addr)
            .ok_or_else(|| format!("no Zigbee device {elm_id}"))?;
        self.devices.remove(elm_id).await?;

        // The hub doesn't store which proxy a device is on. The others reply "unknown device".
        let online: Vec<u16> = self.state().online_proxies.iter().copied().collect();
        for proxy_id in online {
            if let Err(error) = self.proxies.remove(proxy_id, &addr).await {
                tracing::warn!("cannot remove {addr} from proxy {proxy_id}: {error}");
            }
        }
        Ok(())
    }

    pub async fn run(self: &Arc<Self>) -> Result<()> {
        let mut messages = self.proxies.messages();
        let mut presses = RecentPresses::default();
        loop {
            let message = match messages.recv().await {
                Ok(message) => message,
                Err(RecvError::Lagged(missed)) => {
                    tracing::warn!("missed {missed} messages");
                    continue;
                }
                Err(RecvError::Closed) => return Err("MQTT stopped".into()),
            };
            let Some((proxy_id, event)) = self.proxies.parse(&message) else {
                continue;
            };
            if let Err(error) = self.handle(proxy_id, event, &mut presses).await {
                tracing::error!("cannot handle a message of proxy {proxy_id}: {error}");
            }
        }
    }

    async fn handle(
        self: &Arc<Self>,
        proxy_id: u16,
        event: Event,
        presses: &mut RecentPresses,
    ) -> Result<()> {
        match event {
            Event::State(proxy) => {
                let mut state = self.state();
                if proxy.online && proxy.radios.iter().any(|radio| radio == "zigbee") {
                    state.online_proxies.insert(proxy_id);
                } else {
                    state.online_proxies.remove(&proxy_id);
                }
                Ok(())
            }
            Event::Notification(Notification::Joined { addr }) => {
                self.handle_joined(proxy_id, addr).await
            }
            Event::Notification(Notification::Left { addr }) => {
                tracing::info!("{addr} left the network of proxy {proxy_id}");
                Ok(())
            }
            Event::Notification(Notification::Message {
                addr,
                endpoint,
                cluster,
                data,
            }) => {
                let Some(device) = self.find(&addr).await? else {
                    return Ok(());
                };
                if device.info.model.is_none() {
                    // A battery device can answer only just after it sent something.
                    self.start_setup(proxy_id, addr);
                } else if let Some(press) = Press::parse(endpoint, cluster, &data) {
                    let target = Target {
                        proxy_id,
                        addr: &addr,
                        endpoint,
                        cluster,
                    };
                    self.handle_press(&device, target, press, presses).await?;
                }
                Ok(())
            }
        }
    }

    // Devices announce themselves after a restart or wake-up too, not only when they pair.
    async fn handle_joined(self: &Arc<Self>, proxy_id: u16, addr: String) -> Result<()> {
        let device = self.find(&addr).await?;
        let (is_joining, is_done) = {
            let state = self.state();
            (state.is_joining(), state.finished_setups.contains(&addr))
        };
        let needs_setup = match device {
            Some(device) => device.info.model.is_none() || (is_joining && !is_done),
            None if is_joining => {
                self.add(&addr).await?;
                true
            }
            None => false,
        };
        if needs_setup {
            self.start_setup(proxy_id, addr);
        }
        Ok(())
    }

    async fn add(&self, addr: &str) -> Result<()> {
        let elm_id = self.devices.next_elm_id().await?;
        tracing::info!("{addr} joined as device {elm_id}");
        self.devices
            .insert(Device {
                elm_id,
                name: None,
                desc: None,
                source: DeviceSource::Zigbee,
                transport_type: DeviceTransport::Zigbee,
                info: DeviceInfo {
                    mac_addr: Some(addr.to_string()),
                    model: None,
                    fw_version: "0.0.0".into(),
                    props: Vec::new(),
                    acts: Vec::new(),
                },
            })
            .await
    }

    fn start_setup(self: &Arc<Self>, proxy_id: u16, addr: String) {
        if !self.state().running_setups.insert(addr.clone()) {
            return;
        }
        let manager = self.clone();
        tokio::spawn(async move {
            let result = manager.set_up(proxy_id, &addr).await;
            let mut state = manager.state();
            state.running_setups.remove(&addr);
            match result {
                Ok(()) => {
                    state.finished_setups.insert(addr);
                }
                Err(error) => tracing::warn!("cannot set up {addr} yet: {error}"),
            }
        });
    }

    async fn set_up(&self, proxy_id: u16, addr: &str) -> Result<()> {
        let target = Target {
            proxy_id,
            addr,
            endpoint: 1,
            cluster: BASIC,
        };
        let request = zcl::read_payload(&TUYA_FIRST_READ);
        let info = self
            .proxies
            .exchange(target, zcl::READ, &request, zcl::READ_REPLY)
            .await?;
        let manufacturer = zcl::find_text(&info, MANUFACTURER).unwrap_or_default();
        let model = zcl::find_text(&info, MODEL).ok_or("device did not tell its model")?;

        let known = model::find(&manufacturer, &model);
        if let Some(known) = &known {
            let target = Target {
                cluster: known.join_setting.cluster,
                ..target
            };
            let request = zcl::write_payload(&known.join_setting);
            let reply = self
                .proxies
                .exchange(target, zcl::WRITE, &request, zcl::WRITE_REPLY)
                .await?;
            if reply != [0] {
                return Err("device refused its setting".into());
            }
        } else {
            tracing::warn!("{addr} is not supported: {model} by {manufacturer}");
        }

        // Read it again, or this would undo a rename or removal made during the setup.
        if let Some(mut device) = self.find(addr).await? {
            device.info.model = Some(model);
            device.info.props = known.map_or_default(|known| known.props);
            self.devices.insert(device).await?;
        }
        Ok(())
    }

    async fn handle_press(
        &self,
        device: &Device,
        target: Target<'_>,
        press: Press,
        presses: &mut RecentPresses,
    ) -> Result<()> {
        let is_button = device
            .info
            .props
            .get(usize::from(press.prop))
            .is_some_and(|prop| prop.kind() == PropType::Button);
        if !is_button {
            return Ok(());
        }
        if presses.is_new(target.addr, press) {
            self.devices.notify(device.elm_id, press.prop, press.value);
        }
        self.proxies.send(target, &press.reply()).await?;
        Ok(())
    }

    async fn find(&self, addr: &str) -> Result<Option<Device>> {
        let devices = self.devices.list().await?;
        Ok(devices.into_iter().find(|device| {
            device.source == DeviceSource::Zigbee && device.info.mac_addr.as_deref() == Some(addr)
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
