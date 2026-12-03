use std::net::IpAddr;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::define::ProvisionStatus;
use crate::entity::DeviceInfo;
use crate::service::Result;
use crate::service::provision::WifiCredentials;
use crate::transport::ble::Central;
use crate::transport::ble::types::{
    BleDevice, DeviceParams, GattParams, GattWriteParams, ScanParams,
};
use crate::transport::mqtt;

// GATT contract of the MEO firmware's provisioning service.
const SERVICE: &str = "7f5a0000-0f23-4b6a-9f5e-3c2a9f7e0100";
const NETWORK_CONFIG: &str = "7f5a0002-0f23-4b6a-9f5e-3c2a9f7e0100";
const STATUS: &str = "7f5a0003-0f23-4b6a-9f5e-3c2a9f7e0100";
const CAPABILITIES: &str = "7f5a0004-0f23-4b6a-9f5e-3c2a9f7e0100";

// The firmware tries Wi-Fi for 15 s; the rest covers the BLE round trips.
const JOIN_TIMEOUT: Duration = Duration::from_secs(30);
const STATUS_POLL: Duration = Duration::from_millis(500);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NetworkConfig<'a> {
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

pub async fn scan(central: &Central) -> Result<Vec<BleDevice>> {
    let params = ScanParams {
        service_uuid: Some(SERVICE.to_string()),
        ..ScanParams::default()
    };
    central.start_scan(params).await
}

/// Reads the device's info, sends it the Wi-Fi `credentials` and `broker`, and waits until it
/// joins.
pub async fn provision(
    central: &Central,
    addr: &str,
    credentials: &WifiCredentials,
    broker: IpAddr,
    progress: &(dyn Fn(ProvisionStatus) + Sync),
) -> Result<DeviceInfo> {
    progress(ProvisionStatus::Connecting);
    let device = DeviceParams {
        address: addr.to_string(),
    };
    central.connect(device.clone()).await?;

    let result = join(central, addr, credentials, broker, progress).await;

    // Disconnect whether or not the steps succeeded, so the device can be retried.
    if let Err(error) = central.disconnect(device).await {
        warn!("ble disconnect failed address={addr}: {error}");
    }
    result
}

async fn join(
    central: &Central,
    addr: &str,
    credentials: &WifiCredentials,
    broker: IpAddr,
    progress: &(dyn Fn(ProvisionStatus) + Sync),
) -> Result<DeviceInfo> {
    progress(ProvisionStatus::ReadingInfo);
    let info: DeviceInfo =
        serde_json::from_str(&read_characteristic(central, addr, CAPABILITIES).await?)?;

    progress(ProvisionStatus::JoiningNetwork);
    let config = NetworkConfig {
        ssid: &credentials.ssid,
        password: &credentials.password,
        broker_host: broker.to_string(),
        broker_port: mqtt::PORT,
    };
    central
        .write(GattWriteParams {
            address: addr.to_string(),
            service_uuid: SERVICE.to_string(),
            characteristic_uuid: NETWORK_CONFIG.to_string(),
            encoding: None,
            value: serde_json::to_string(&config)?,
        })
        .await?;

    wait_joined(central, addr).await?;
    Ok(info)
}

async fn wait_joined(central: &Central, addr: &str) -> Result<()> {
    let deadline = Instant::now() + JOIN_TIMEOUT;
    while Instant::now() < deadline {
        let status: Status =
            serde_json::from_str(&read_characteristic(central, addr, STATUS).await?)?;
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

async fn read_characteristic(
    central: &Central,
    addr: &str,
    characteristic: &str,
) -> Result<String> {
    let value = central
        .read(GattParams {
            address: addr.to_string(),
            service_uuid: SERVICE.to_string(),
            characteristic_uuid: characteristic.to_string(),
            encoding: None,
        })
        .await?;
    Ok(value.value)
}
