mod message;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

use hub::entity::DeviceSource;
use hub::service::DeviceService;
use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;

use crate::Result;
use message::{Op, Request, Response, error_message, request_topic, response_topic};

const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

/// Reads, writes and invokes MEO devices over MQTT; props and acts are addressed by their index in
/// the device's info.
pub struct Controller {
    devices: DeviceService,
    mqtt: Option<Arc<dyn Mqtt>>,
    seq: AtomicU32,
}

impl Controller {
    #[must_use]
    pub fn new(devices: DeviceService, mqtt: Option<Arc<dyn Mqtt>>) -> Self {
        Self {
            devices,
            mqtt,
            seq: AtomicU32::new(0),
        }
    }

    /// The current raw value of a prop.
    ///
    /// # Errors
    ///
    /// Returns an error if the device is unknown, offline, does not reply, or rejects the request.
    pub async fn read(&self, dev_id: Uuid, prop: u8) -> Result<i16> {
        let value = self.send(dev_id, Op::Read, Some(prop), None, None).await?;
        value.ok_or_else(|| "device replied without a value".into())
    }

    /// Writes a raw value to a prop and returns the value the device now holds.
    ///
    /// # Errors
    ///
    /// Returns an error if the device is unknown, offline, does not reply, or rejects the request.
    pub async fn write(&self, dev_id: Uuid, prop: u8, value: i16) -> Result<i16> {
        let value = self
            .send(dev_id, Op::Write, Some(prop), None, Some(value))
            .await?;
        value.ok_or_else(|| "device replied without a value".into())
    }

    /// Runs an act with an optional argument. After a timeout the act may still have run.
    ///
    /// # Errors
    ///
    /// Returns an error if the device is unknown, offline, does not reply, or rejects the request.
    pub async fn invoke(&self, dev_id: Uuid, act: u8, value: Option<i16>) -> Result<()> {
        self.send(dev_id, Op::Invoke, None, Some(act), value)
            .await?;
        Ok(())
    }

    async fn send(
        &self,
        dev_id: Uuid,
        op: Op,
        prop: Option<u8>,
        act: Option<u8>,
        value: Option<i16>,
    ) -> Result<Option<i16>> {
        let mqtt = self
            .mqtt
            .as_deref()
            .ok_or("MQTT is not available on this hub")?;
        let device = self
            .devices
            .get(dev_id)
            .await?
            .ok_or_else(|| format!("no device {dev_id}"))?;
        if device.source != DeviceSource::Native {
            return Err(format!("device {dev_id} is not a MEO device").into());
        }
        let request = Request {
            seq: self.seq.fetch_add(1, Ordering::Relaxed),
            op,
            prop,
            act,
            value,
        };
        exchange(mqtt, dev_id, &request).await
    }
}

async fn exchange(mqtt: &dyn Mqtt, dev_id: Uuid, request: &Request) -> Result<Option<i16>> {
    // Listen before publishing, so a fast reply is not missed.
    let mut messages = mqtt.messages();
    mqtt.publish(Message {
        topic: request_topic(dev_id),
        payload: serde_json::to_vec(request)?,
    })
    .await?;

    let topic = response_topic(dev_id);
    let reply = async {
        loop {
            let message = match messages.recv().await {
                Ok(message) => message,
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return Err("MQTT broker stopped".into()),
            };
            if message.topic != topic {
                continue;
            }
            // Replies to other requests share the topic.
            match serde_json::from_slice::<Response>(&message.payload) {
                Ok(response) if response.seq == request.seq => return Ok(response),
                Ok(_) => {}
                Err(error) => tracing::warn!("invalid reply on {topic}: {error}"),
            }
        }
    };
    let response: Result<Response> = tokio::time::timeout(REPLY_TIMEOUT, reply)
        .await
        .map_err(|_| "device did not reply in time")?;
    let response = response?;
    if response.ok {
        Ok(response.value)
    } else {
        Err(error_message(response.error).into())
    }
}
