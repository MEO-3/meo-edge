use std::net::IpAddr;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tracing::warn;
use uuid::{Uuid, uuid};

use hub::entity::{Device, DeviceInfo, DeviceSource, DeviceTransport};
use hub::transport::ble::Ble;
use hub::transport::ble::types::{BleDevice, Characteristic, ScanParams};
use hub::transport::mqtt;

use crate::Result;
use crate::entity::ProvisionStatus;
use crate::provision::WifiCredentials;

// GATT contract of the MEO firmware's provisioning service.
const SERVICE: Uuid = uuid!("7f5a0000-0f23-4b6a-9f5e-3c2a9f7e0100");
const NETWORK_CONFIG: Characteristic =
    characteristic(uuid!("7f5a0002-0f23-4b6a-9f5e-3c2a9f7e0100"));
const STATUS: Characteristic = characteristic(uuid!("7f5a0003-0f23-4b6a-9f5e-3c2a9f7e0100"));
const CAPABILITIES: Characteristic = characteristic(uuid!("7f5a0004-0f23-4b6a-9f5e-3c2a9f7e0100"));

const fn characteristic(uuid: Uuid) -> Characteristic {
    Characteristic {
        service_uuid: SERVICE,
        uuid,
    }
}

// The firmware tries Wi-Fi for 15 s; the rest covers the BLE round trips.
const JOIN_TIMEOUT: Duration = Duration::from_secs(30);
const STATUS_POLL: Duration = Duration::from_millis(500);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NetworkConfig<'a> {
    elm_id: u16,
    ssid: &'a str,
    password: &'a str,
    broker_host: String,
    broker_port: u16,
}

#[derive(Deserialize)]
struct Status {
    state: String,
    message: Option<String>,
}

pub async fn scan(central: &dyn Ble) -> Result<Vec<BleDevice>> {
    let params = ScanParams {
        service_uuid: Some(SERVICE),
        ..ScanParams::default()
    };
    central.scan(params).await
}

/// Reads the device's info, sends it `elm_id`, the Wi-Fi `credentials` and `broker`, and waits until
/// it joins. The returned device is not saved yet.
pub async fn provision(
    central: &dyn Ble,
    addr: &str,
    elm_id: u16,
    credentials: &WifiCredentials,
    broker: IpAddr,
    progress: &(dyn Fn(ProvisionStatus) + Sync),
) -> Result<Device> {
    progress(ProvisionStatus::Connecting);
    central.connect(addr).await?;

    let result = join(central, addr, elm_id, credentials, broker, progress).await;

    // Disconnect whether or not the steps succeeded, so the device can be retried.
    if let Err(error) = central.disconnect(addr).await {
        warn!("ble disconnect failed address={addr}: {error}");
    }
    result
}

async fn join(
    central: &dyn Ble,
    addr: &str,
    elm_id: u16,
    credentials: &WifiCredentials,
    broker: IpAddr,
    progress: &(dyn Fn(ProvisionStatus) + Sync),
) -> Result<Device> {
    progress(ProvisionStatus::ReadingInfo);
    let info: DeviceInfo = serde_json::from_slice(&central.read(addr, CAPABILITIES).await?)?;
    let device = Device {
        elm_id,
        name: None,
        desc: None,
        source: DeviceSource::Native,
        transport_type: DeviceTransport::Lan,
        info,
    };

    progress(ProvisionStatus::JoiningNetwork);
    let config = NetworkConfig {
        elm_id,
        ssid: &credentials.ssid,
        password: &credentials.password,
        broker_host: broker.to_string(),
        broker_port: mqtt::PORT,
    };
    central
        .write(addr, NETWORK_CONFIG, &serde_json::to_vec(&config)?)
        .await?;

    wait_joined(central, addr).await?;
    Ok(device)
}

async fn wait_joined(central: &dyn Ble, addr: &str) -> Result<()> {
    let deadline = Instant::now() + JOIN_TIMEOUT;
    while Instant::now() < deadline {
        let status: Status = serde_json::from_slice(&central.read(addr, STATUS).await?)?;
        match status.state.as_str() {
            "connected" => return Ok(()),
            "failed" => {
                return Err(status
                    .message
                    .unwrap_or_else(|| "device failed to join Wi-Fi".to_string())
                    .into());
            }
            _ => tokio::time::sleep(STATUS_POLL).await,
        }
    }
    Err("timed out waiting for the device to join Wi-Fi".into())
}
