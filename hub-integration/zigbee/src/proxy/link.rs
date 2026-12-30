use std::fmt::Display;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;
use serde::de::DeserializeOwned;
use tokio::sync::broadcast::Receiver;

use super::message::{Event, Reply, Request, error_message};
use crate::Result;

/// The MQTT topics that a hub shares with its proxies.
pub struct Link {
    mqtt: Arc<dyn Mqtt>,
    topic_prefix: String,
    seq: AtomicU32,
}

impl Link {
    pub fn new(hub_id: impl Display, mqtt: Arc<dyn Mqtt>) -> Self {
        Self {
            mqtt,
            topic_prefix: format!("meo/v1/hub/{hub_id}/proxy/"),
            seq: AtomicU32::new(0),
        }
    }

    pub fn subscribe(&self) -> Receiver<Message> {
        self.mqtt.messages()
    }

    /// Returns the `seq` that the reply will have.
    pub async fn publish(&self, proxy_id: u16, mut request: Request<'_>) -> Result<u32> {
        request.seq = self.seq.fetch_add(1, Ordering::Relaxed);
        self.mqtt
            .publish(Message {
                topic: format!("{}{proxy_id}/zigbee/req", self.topic_prefix),
                payload: serde_json::to_vec(&request)?,
            })
            .await?;
        Ok(request.seq)
    }

    pub fn parse_event(&self, message: &Message) -> Option<(u16, Event)> {
        let (proxy_id, topic) = self.split_topic(message)?;
        let event = match topic {
            "state" => Event::State(decode(message)?),
            "zigbee/notify" => Event::Notification(decode(message)?),
            _ => return None,
        };
        Some((proxy_id, event))
    }

    /// Returns `None` if `message` is not the reply to the request with this `seq`.
    pub fn parse_reply(&self, message: &Message, proxy_id: u16, seq: u32) -> Option<Result<()>> {
        if self.split_topic(message)? != (proxy_id, "zigbee/res") {
            return None;
        }
        let reply: Reply = decode(message)?;
        if reply.seq != seq {
            return None;
        }
        Some(if reply.ok {
            Ok(())
        } else {
            Err(error_message(reply.error).into())
        })
    }

    fn split_topic<'a>(&self, message: &'a Message) -> Option<(u16, &'a str)> {
        let topic = message.topic.strip_prefix(&self.topic_prefix)?;
        let (proxy_id, topic) = topic.split_once('/')?;
        Some((proxy_id.parse().ok()?, topic))
    }
}

fn decode<T: DeserializeOwned>(message: &Message) -> Option<T> {
    serde_json::from_slice(&message.payload)
        .inspect_err(|error| tracing::warn!("invalid message on {}: {error}", message.topic))
        .ok()
}
