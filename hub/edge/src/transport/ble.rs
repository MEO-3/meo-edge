use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use bluer::gatt::remote;
use bluer::{
    Adapter, AdapterEvent, Address, Device, DiscoveryFilter, DiscoveryTransport, Session, Uuid,
};
use futures_util::StreamExt;
use futures_util::future::BoxFuture;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;

use hub::Result;
use hub::transport::ble::Ble;
use hub::transport::ble::types::{BleDevice, Characteristic, ScanParams};
use serde::Serialize;
use tracing::{debug, info, warn};

const CONNECT_ATTEMPTS: u32 = 3;
const SERVICES_RESOLVED_TIMEOUT: Duration = Duration::from_secs(10);
const SERVICES_RESOLVED_POLL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterStatus {
    pub available: bool,
    pub name: Option<String>,
    pub powered: bool,
    pub discovering: bool,
}

/// A value a device sent for a subscribed characteristic.
#[derive(Clone, Debug)]
pub struct Notification {
    pub address: String,
    pub characteristic: Characteristic,
    pub value: Vec<u8>,
}

pub struct Central {
    // GATT notifications flow out through this channel to whoever owns the receiver.
    events: UnboundedSender<Notification>,
    // Live notify-forwarder tasks.
    subscriptions: Mutex<HashMap<(String, Characteristic), JoinHandle<()>>>,
}

impl Central {
    #[must_use]
    pub fn new(events: UnboundedSender<Notification>) -> Self {
        Self {
            events,
            subscriptions: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the default adapter's status; `available` is false when there is none.
    ///
    /// # Errors
    ///
    /// Returns an error if the `BlueZ` session or an adapter query fails.
    pub async fn adapter_status(&self) -> Result<AdapterStatus> {
        let session = Session::new().await?;
        let Some(adapter) = self.default_adapter_if_available(&session).await? else {
            warn!("no BLE adapter available");
            return Ok(AdapterStatus {
                available: false,
                name: None,
                powered: false,
                discovering: false,
            });
        };

        let status = self.adapter_status_from_adapter(&adapter).await?;
        debug!("adapter status: {status:?}");
        Ok(status)
    }

    /// Powers the default adapter on or off and returns its status.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no adapter or `BlueZ` rejects the change.
    pub async fn set_powered(&self, enabled: bool) -> Result<AdapterStatus> {
        let adapter = self.adapter().await?;
        info!("setting adapter {} powered={enabled}", adapter.name());
        adapter.set_powered(enabled).await?;
        self.adapter_status_from_adapter(&adapter).await
    }

    /// Scans for LE devices until the timeout, filtered by name prefix and service UUID.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no adapter or discovery fails.
    pub async fn start_scan(&self, params: ScanParams) -> Result<Vec<BleDevice>> {
        let ScanParams {
            timeout,
            name_prefix,
            service_uuid,
        } = params;
        let adapter = self.adapter().await?;

        if !adapter.is_powered().await? {
            info!("powering adapter before scan");
            adapter.set_powered(true).await?;
        }

        info!(
            "scan start adapter={} timeout_ms={} name_prefix={:?} service_uuid={:?}",
            adapter.name(),
            timeout.as_millis(),
            name_prefix,
            service_uuid
        );

        adapter
            .set_discovery_filter(Self::discovery_filter(service_uuid))
            .await?;

        let mut devices = BTreeMap::<String, BleDevice>::new();
        let mut stream = adapter.discover_devices().await?;
        let deadline = Instant::now() + timeout;

        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }

            let remaining = deadline.saturating_duration_since(now);
            match tokio::time::timeout(remaining, stream.next()).await {
                Ok(Some(AdapterEvent::DeviceAdded(address))) => {
                    if let Some(device) = self
                        .read_device(&adapter, address, name_prefix.as_deref(), service_uuid)
                        .await?
                    {
                        debug!("scan device: {:?}", device);
                        devices.insert(device.address.clone(), device);
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => break,
            }
        }

        let devices: Vec<BleDevice> = devices.into_values().collect();
        info!("scan finished devices={}", devices.len());
        Ok(devices)
    }

    /// Lists the devices `BlueZ` knows about.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no adapter or a `BlueZ` query fails.
    pub async fn devices(&self) -> Result<Vec<BleDevice>> {
        let adapter = self.adapter().await?;
        let addresses = adapter.device_addresses().await?;
        let mut devices = Vec::with_capacity(addresses.len());

        for address in addresses {
            if let Some(device) = self.read_device(&adapter, address, None, None).await? {
                devices.push(device);
            }
        }

        debug!("device list count={}", devices.len());
        Ok(devices)
    }

    /// Connects to a device, retrying, and waits for its GATT services to resolve.
    ///
    /// # Errors
    ///
    /// Returns an error if the address is invalid, every connect attempt fails, or the services
    /// do not resolve in time.
    pub async fn connect(&self, address: &str) -> Result<BleDevice> {
        let adapter = self.adapter().await?;
        let device = Self::device(&adapter, address)?;

        if device.is_connected().await? {
            debug!("already connected address={address}");
        } else {
            self.connect_with_retry(&device, address).await?;
        }

        self.await_services_resolved(&device, address).await?;

        self.read_device(&adapter, address.parse()?, None, None)
            .await?
            .ok_or_else(|| format!("device not found after connect: {address}").into())
    }

    /// Drops the device's subscriptions and disconnects it.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no adapter, the address is invalid, or the disconnect fails.
    pub async fn disconnect(&self, address: &str) -> Result<()> {
        self.drop_subscriptions(address);

        let adapter = self.adapter().await?;
        let device = Self::device(&adapter, address)?;
        if device.is_connected().await? {
            device.disconnect().await?;
        }
        info!("disconnected address={address}");
        Ok(())
    }

    /// Reads a characteristic.
    ///
    /// # Errors
    ///
    /// Returns an error if the device, service or characteristic is not found, or the read fails.
    pub async fn read(&self, address: &str, characteristic: Characteristic) -> Result<Vec<u8>> {
        let adapter = self.adapter().await?;
        let device = Self::device(&adapter, address)?;
        let value = self
            .find_characteristic(&device, characteristic)
            .await?
            .read()
            .await?;
        debug!(
            "gatt read address={address} characteristic={} bytes={}",
            characteristic.uuid,
            value.len()
        );
        Ok(value)
    }

    /// Writes a value to a characteristic.
    ///
    /// # Errors
    ///
    /// Returns an error if the device, service or characteristic is not found, or the write
    /// fails.
    pub async fn write(
        &self,
        address: &str,
        characteristic: Characteristic,
        value: &[u8],
    ) -> Result<()> {
        let adapter = self.adapter().await?;
        let device = Self::device(&adapter, address)?;
        self.find_characteristic(&device, characteristic)
            .await?
            .write(value)
            .await?;
        debug!(
            "gatt write address={address} characteristic={} bytes={}",
            characteristic.uuid,
            value.len()
        );
        Ok(())
    }

    /// Forwards a characteristic's notifications to the events channel, replacing any existing
    /// subscription to it.
    ///
    /// # Errors
    ///
    /// Returns an error if the device, service or characteristic is not found, or notify fails.
    ///
    /// # Panics
    ///
    /// Panics if the subscriptions lock is poisoned.
    pub async fn subscribe(&self, address: &str, characteristic: Characteristic) -> Result<()> {
        let adapter = self.adapter().await?;
        let device = Self::device(&adapter, address)?;
        let remote = self.find_characteristic(&device, characteristic).await?;

        let mut stream = Box::pin(remote.notify().await?);
        let events = self.events.clone();
        let key = (address.to_string(), characteristic);
        let address = address.to_string();

        // The task owns the remote characteristic (and with it the session), keeping
        // the notify stream alive until the device disconnects, the stream
        // ends, or an unsubscribe/disconnect aborts it.
        let handle = tokio::spawn(async move {
            let _remote = remote;
            while let Some(value) = stream.next().await {
                let notification = Notification {
                    address: address.clone(),
                    characteristic,
                    value,
                };
                if events.send(notification).is_err() {
                    break;
                }
            }
            debug!(
                "notify stream ended address={address} characteristic={}",
                characteristic.uuid
            );
        });

        info!(
            "subscribed address={} characteristic={}",
            key.0, characteristic.uuid
        );
        if let Some(previous) = self
            .subscriptions
            .lock()
            .expect("subscriptions lock poisoned")
            .insert(key, handle)
        {
            previous.abort();
        }
        Ok(())
    }

    /// Stops forwarding a characteristic's notifications.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no subscription to the characteristic.
    ///
    /// # Panics
    ///
    /// Panics if the subscriptions lock is poisoned.
    pub fn unsubscribe(&self, address: &str, characteristic: Characteristic) -> Result<()> {
        let removed = self
            .subscriptions
            .lock()
            .expect("subscriptions lock poisoned")
            .remove(&(address.to_string(), characteristic));
        let Some(handle) = removed else {
            return Err(format!(
                "no subscription for address={address} characteristic={}",
                characteristic.uuid
            )
            .into());
        };
        handle.abort();
        info!(
            "unsubscribed address={address} characteristic={}",
            characteristic.uuid
        );
        Ok(())
    }

    async fn adapter(&self) -> Result<Adapter> {
        let session = Session::new().await?;
        Ok(session.default_adapter().await?)
    }

    fn device(adapter: &Adapter, address: &str) -> Result<Device> {
        let address = address.parse::<Address>()?;
        Ok(adapter.device(address)?)
    }

    // BlueZ LE connects abort spuriously (le-connection-abort-by-local); a few
    // attempts is the standard workaround.
    async fn connect_with_retry(&self, device: &Device, address: &str) -> Result<()> {
        let mut last_error: Option<hub::Error> = None;
        for attempt in 1..=CONNECT_ATTEMPTS {
            info!("connecting address={address} attempt={attempt}/{CONNECT_ATTEMPTS}");
            match device.connect().await {
                Ok(()) => return Ok(()),
                Err(error) => {
                    warn!("connect attempt {attempt} failed address={address}: {error}");
                    last_error = Some(error.into());
                }
            }
        }
        Err(last_error.unwrap_or_else(|| format!("connect failed: {address}").into()))
    }

    // The first gatt.read must not race BlueZ service discovery.
    async fn await_services_resolved(&self, device: &Device, address: &str) -> Result<()> {
        let deadline = Instant::now() + SERVICES_RESOLVED_TIMEOUT;
        while Instant::now() < deadline {
            if device.is_services_resolved().await? {
                return Ok(());
            }
            tokio::time::sleep(SERVICES_RESOLVED_POLL).await;
        }
        Err(format!("services not resolved in time: {address}").into())
    }

    async fn find_characteristic(
        &self,
        device: &Device,
        Characteristic { service_uuid, uuid }: Characteristic,
    ) -> Result<remote::Characteristic> {
        for service in device.services().await? {
            if service.uuid().await? != service_uuid {
                continue;
            }
            for characteristic in service.characteristics().await? {
                if characteristic.uuid().await? == uuid {
                    return Ok(characteristic);
                }
            }
            return Err(
                format!("characteristic {uuid} not found in service {service_uuid}").into(),
            );
        }
        Err(format!("service {service_uuid} not found on device").into())
    }

    fn drop_subscriptions(&self, address: &str) {
        let mut subscriptions = self
            .subscriptions
            .lock()
            .expect("subscriptions lock poisoned");
        subscriptions.retain(|(subscribed_address, _), handle| {
            if subscribed_address == address {
                handle.abort();
                false
            } else {
                true
            }
        });
    }

    async fn default_adapter_if_available(&self, session: &Session) -> Result<Option<Adapter>> {
        if session.adapter_names().await?.is_empty() {
            return Ok(None);
        }
        Ok(Some(session.default_adapter().await?))
    }

    async fn adapter_status_from_adapter(&self, adapter: &Adapter) -> Result<AdapterStatus> {
        Ok(AdapterStatus {
            available: true,
            name: Some(adapter.name().to_string()),
            powered: adapter.is_powered().await?,
            discovering: adapter.is_discovering().await?,
        })
    }

    fn discovery_filter(service_uuid: Option<Uuid>) -> DiscoveryFilter {
        let mut uuids = HashSet::new();
        if let Some(uuid) = service_uuid {
            uuids.insert(uuid);
        }

        DiscoveryFilter {
            uuids,
            transport: DiscoveryTransport::Le,
            ..Default::default()
        }
    }

    async fn read_device(
        &self,
        adapter: &Adapter,
        address: Address,
        name_prefix: Option<&str>,
        service_uuid: Option<Uuid>,
    ) -> Result<Option<BleDevice>> {
        let device = adapter.device(address)?;
        let name = device.name().await.unwrap_or(None);
        let service_uuids_set = device.uuids().await.unwrap_or(None).unwrap_or_default();

        if let Some(prefix) = name_prefix
            && !name.as_deref().unwrap_or_default().starts_with(prefix)
        {
            return Ok(None);
        }

        if let Some(uuid) = service_uuid
            && !service_uuids_set.contains(&uuid)
        {
            return Ok(None);
        }

        let mut service_uuids: Vec<Uuid> = service_uuids_set.into_iter().collect();
        service_uuids.sort();

        Ok(Some(BleDevice {
            address: address.to_string(),
            name,
            rssi: device.rssi().await.unwrap_or(None),
            service_uuids,
            connected: device.is_connected().await.unwrap_or(false),
            paired: device.is_paired().await.unwrap_or(false),
            trusted: device.is_trusted().await.unwrap_or(false),
        }))
    }
}

impl Ble for Central {
    fn scan(&self, params: ScanParams) -> BoxFuture<'_, Result<Vec<BleDevice>>> {
        Box::pin(self.start_scan(params))
    }

    fn connect<'a>(&'a self, address: &'a str) -> BoxFuture<'a, Result<BleDevice>> {
        Box::pin(Central::connect(self, address))
    }

    fn disconnect<'a>(&'a self, address: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(Central::disconnect(self, address))
    }

    fn read<'a>(
        &'a self,
        address: &'a str,
        characteristic: Characteristic,
    ) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(Central::read(self, address, characteristic))
    }

    fn write<'a>(
        &'a self,
        address: &'a str,
        characteristic: Characteristic,
        value: &'a [u8],
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(Central::write(self, address, characteristic, value))
    }
}
