mod interview;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use crate::Result;
use crate::devices::Devices;
use crate::protocol::Client;
use crate::proxy::Proxies;

const MAX_JOIN_SECONDS: u8 = 254;

/// Adds the devices that join while joining is open, and sets them up.
pub struct Provisioner {
    devices: Devices,
    proxies: Arc<Proxies>,
    client: Arc<Client>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    joining_until: Option<Instant>,
    running_setups: HashSet<String>,
    /// Since joining was last opened.
    finished_setups: HashSet<String>,
}

impl State {
    fn is_joining(&self) -> bool {
        self.joining_until.is_some_and(|end| Instant::now() < end)
    }
}

impl Provisioner {
    pub fn new(devices: Devices, proxies: Arc<Proxies>, client: Arc<Client>) -> Self {
        Self {
            devices,
            proxies,
            client,
            state: Mutex::default(),
        }
    }

    /// Opens joining for `duration` seconds; `0` closes it.
    pub async fn set_joining(&self, duration: u8) -> Result<()> {
        if duration > MAX_JOIN_SECONDS {
            return Err(format!("duration must be at most {MAX_JOIN_SECONDS}").into());
        }
        let is_opening = duration > 0;
        {
            let mut state = self.state();
            state.joining_until =
                is_opening.then(|| Instant::now() + Duration::from_secs(duration.into()));
            state.finished_setups.clear();
        }
        let is_accepted = self.proxies.set_joining(duration).await;
        if is_opening && !is_accepted {
            self.state().joining_until = None;
            return Err("no Zigbee radio proxy could open joining".into());
        }
        Ok(())
    }

    // Devices announce themselves after a restart or wake-up too, not only when they pair.
    pub async fn handle_joined(self: &Arc<Self>, proxy_id: u16, addr: String) -> Result<()> {
        let device = self.devices.find(&addr).await?;
        let (is_joining, is_done) = {
            let state = self.state();
            (state.is_joining(), state.finished_setups.contains(&addr))
        };
        let needs_setup = match device {
            Some(device) => device.info.model.is_none() || (is_joining && !is_done),
            None if is_joining => {
                self.devices.add(&addr).await?;
                true
            }
            None => false,
        };
        if needs_setup {
            self.start_setup(proxy_id, addr);
        }
        Ok(())
    }

    /// Does nothing if the setup of this device is already running.
    pub fn start_setup(self: &Arc<Self>, proxy_id: u16, addr: String) {
        if !self.state().running_setups.insert(addr.clone()) {
            return;
        }
        let provisioner = self.clone();
        tokio::spawn(async move {
            let result = provisioner.set_up(proxy_id, &addr).await;
            let mut state = provisioner.state();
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
        let identity = interview::run(&self.client, proxy_id, addr).await?;
        self.devices.set_identity(addr, identity).await
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
