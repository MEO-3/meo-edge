use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use hub::entity::Device;
use hub::service::DeviceService;
use tokio::time::Instant;

use crate::protocol::{Client, Frame};
use crate::proxy::Target;
use crate::{Result, product};

// Copies of one message share a sequence number; a TS004F sent them for up to 2.2 s.
const REPEAT_TIME: Duration = Duration::from_secs(5);

/// Reports the values that devices send, each once, even if the device repeats it.
pub struct Notifier {
    devices: DeviceService,
    client: Arc<Client>,
    recent: Mutex<Vec<RecentMessage>>,
}

struct RecentMessage {
    elm_id: u16,
    endpoint: u8,
    cluster: u16,
    seq: u8,
    at: Instant,
}

impl Notifier {
    pub fn new(devices: DeviceService, client: Arc<Client>) -> Self {
        Self {
            devices,
            client,
            recent: Mutex::default(),
        }
    }

    pub async fn handle(&self, device: &Device, source: Target<'_>, data: &[u8]) -> Result<()> {
        let (Some(manufacturer), Some(model)) = (&device.info.manufacturer, &device.info.model)
        else {
            return Ok(());
        };
        let Some(product) = product::find(manufacturer, model) else {
            return Ok(());
        };
        let Some(frame) = Frame::parse(data) else {
            return Ok(());
        };
        let values = product.decode(source.endpoint, source.cluster, &frame);
        if values.is_empty() {
            return Ok(());
        }
        if self.is_new(device.elm_id, source, frame.seq) {
            for (prop, value) in values {
                self.devices.notify(device.elm_id, prop, value);
            }
        }
        self.client.confirm(source, &frame).await
    }

    fn is_new(&self, elm_id: u16, source: Target<'_>, seq: u8) -> bool {
        let mut recent = self.recent.lock().unwrap_or_else(PoisonError::into_inner);
        recent.retain(|message| message.at.elapsed() < REPEAT_TIME);
        let is_repeated = recent.iter().any(|message| {
            message.elm_id == elm_id
                && message.endpoint == source.endpoint
                && message.cluster == source.cluster
                && message.seq == seq
        });
        if !is_repeated {
            recent.push(RecentMessage {
                elm_id,
                endpoint: source.endpoint,
                cluster: source.cluster,
                seq,
                at: Instant::now(),
            });
        }
        !is_repeated
    }
}
