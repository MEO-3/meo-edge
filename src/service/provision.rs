mod ble;

use std::collections::HashMap;
use std::net::{IpAddr, UdpSocket};
use std::sync::{Mutex, PoisonError};

use tokio::sync::mpsc;
use uuid::Uuid;

use crate::define::{ProvisionMethod, ProvisionStatus, Source, Transport};
use crate::entity::{Device, DeviceInfo, DeviceProvision};
use crate::service::Result;
use crate::service::device::Registry;
use crate::transport::ble::Central;
use crate::transport::ble::types::BleDevice;

/// Wi-Fi network a provisioned device joins.
pub struct WifiCredentials {
    pub ssid: String,
    pub password: String,
}

/// Onboards devices onto the edge and tracks each session's progress by device address.
pub struct Provisioner {
    central: Central,
    devices: Registry,
    sessions: Mutex<HashMap<String, DeviceProvision>>,
    // Held for a whole session: there is one BLE adapter, and parallel GATT connections are
    // unreliable.
    busy: tokio::sync::Mutex<()>,
}

impl Provisioner {
    #[must_use]
    pub fn new(devices: Registry) -> Self {
        // Provisioning polls the status characteristic, so GATT notifications have no receiver.
        let (events, _) = mpsc::unbounded_channel();
        Self {
            central: Central::new(events),
            devices,
            sessions: Mutex::default(),
            busy: tokio::sync::Mutex::new(()),
        }
    }

    /// Scans for devices advertising the MEO BLE provisioning service.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no BLE adapter or the scan fails.
    pub async fn scan(&self) -> Result<Vec<BleDevice>> {
        ble::scan(&self.central).await
    }

    /// The latest session for the device at `addr`.
    #[must_use]
    pub fn session(&self, addr: &str) -> Option<DeviceProvision> {
        self.sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(addr)
            .cloned()
    }

    /// Provisions the device at `addr` onto the Wi-Fi network in `credentials` and saves it; a
    /// device already known by its MAC address keeps its id.
    ///
    /// # Errors
    ///
    /// Returns an error if another session is running, the method is not supported, a
    /// provisioning step fails, or the device cannot be saved.
    pub async fn provision(
        &self,
        method: ProvisionMethod,
        addr: &str,
        credentials: &WifiCredentials,
    ) -> Result<Device> {
        let Ok(_busy) = self.busy.try_lock() else {
            return Err("a device is already being provisioned".into());
        };

        self.sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                addr.to_string(),
                DeviceProvision {
                    method,
                    addr: addr.to_string(),
                    status: ProvisionStatus::Created,
                    message: None,
                    info: None,
                },
            );

        // An async block so that a failing step still marks the session failed below.
        let result: Result<Device> = async {
            let broker = local_ip()?;
            let progress = |status| self.update(addr, |session| session.status = status);
            let info = match method {
                ProvisionMethod::Ble => {
                    ble::provision(&self.central, addr, credentials, broker, &progress).await?
                }
                ProvisionMethod::Lan => {
                    return Err("LAN provisioning is not supported yet".into());
                }
            };
            self.save(info).await
        }
        .await;

        self.update(addr, |session| match &result {
            Ok(device) => {
                session.status = ProvisionStatus::Provisioned;
                session.info = Some(device.info.clone());
            }
            Err(error) => {
                session.status = ProvisionStatus::Failed;
                session.message = Some(error.to_string());
            }
        });
        result
    }

    async fn save(&self, info: DeviceInfo) -> Result<Device> {
        let existing = match info.mac_addr.as_deref() {
            Some(mac_addr) => self.devices.find_by_mac(mac_addr).await?,
            None => None,
        };
        let device = match existing {
            Some(device) => Device { info, ..device },
            None => Device {
                dev_id: Uuid::new_v4(),
                name: None,
                desc: None,
                source: Source::Native,
                transport_type: Transport::Lan,
                info,
            },
        };
        self.devices.insert(device.clone()).await?;
        Ok(device)
    }

    fn update(&self, addr: &str, f: impl FnOnce(&mut DeviceProvision)) {
        if let Some(session) = self
            .sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_mut(addr)
        {
            f(session);
        }
    }
}

// IP of the interface on the default route. Connecting a UDP socket only selects the route;
// no packet is sent.
fn local_ip() -> Result<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect("8.8.8.8:80")?;
    Ok(socket.local_addr()?.ip())
}
