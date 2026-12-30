use hub::entity::{Device, DeviceInfo, DeviceProp, DeviceSource, DeviceTransport};
use hub::service::DeviceService;

use crate::Result;

/// What a device is, once it has told.
pub struct Identity {
    pub manufacturer: String,
    pub model: String,
    /// Empty if the product is not supported.
    pub props: Vec<DeviceProp>,
}

/// The hub's Zigbee devices, by their IEEE address.
#[derive(Clone)]
pub struct Devices {
    service: DeviceService,
}

impl Devices {
    pub fn new(service: DeviceService) -> Self {
        Self { service }
    }

    pub async fn find(&self, addr: &str) -> Result<Option<Device>> {
        let devices = self.service.list().await?;
        Ok(devices.into_iter().find(|device| {
            device.source == DeviceSource::Zigbee && device.info.mac_addr.as_deref() == Some(addr)
        }))
    }

    pub async fn add(&self, addr: &str) -> Result<()> {
        let elm_id = self.service.next_elm_id().await?;
        tracing::info!("{addr} joined as device {elm_id}");
        self.service
            .insert(Device {
                elm_id,
                name: None,
                desc: None,
                source: DeviceSource::Zigbee,
                transport_type: DeviceTransport::Zigbee,
                info: DeviceInfo {
                    mac_addr: Some(addr.to_string()),
                    manufacturer: None,
                    model: None,
                    fw_version: "0.0.0".into(),
                    props: Vec::new(),
                    acts: Vec::new(),
                },
            })
            .await
    }

    /// Does nothing if the device was removed.
    pub async fn set_identity(&self, addr: &str, identity: Identity) -> Result<()> {
        if let Some(mut device) = self.find(addr).await? {
            device.info.manufacturer = Some(identity.manufacturer);
            device.info.model = Some(identity.model);
            device.info.props = identity.props;
            self.service.insert(device).await?;
        }
        Ok(())
    }

    /// Returns the address of the removed device.
    pub async fn remove(&self, elm_id: u16) -> Result<String> {
        let addr = self
            .service
            .get(elm_id)
            .await?
            .filter(|device| device.source == DeviceSource::Zigbee)
            .and_then(|device| device.info.mac_addr)
            .ok_or_else(|| format!("no Zigbee device {elm_id}"))?;
        self.service.remove(elm_id).await?;
        Ok(addr)
    }
}
