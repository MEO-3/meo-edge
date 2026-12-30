mod message;

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::Duration;

use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;
use serde::de::DeserializeOwned;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

use crate::Result;
use crate::zcl::{self, Frame};
use message::{Op, Reply, Request, error_message};

pub use message::{Notification, State};

const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
const DEVICE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Proxies {
    mqtt: Arc<dyn Mqtt>,
    topic_prefix: String,
    seq: AtomicU32,
    frame_seq: AtomicU8,
}

#[derive(Clone, Copy)]
pub struct Target<'a> {
    pub proxy_id: u16,
    pub addr: &'a str,
    pub endpoint: u8,
    pub cluster: u16,
}

pub enum Event {
    State(State),
    Notification(Notification),
}

impl Proxies {
    pub fn new(hub_id: impl std::fmt::Display, mqtt: Arc<dyn Mqtt>) -> Self {
        Self {
            mqtt,
            topic_prefix: format!("meo/v1/hub/{hub_id}/proxy/"),
            seq: AtomicU32::new(0),
            frame_seq: AtomicU8::new(0),
        }
    }

    pub fn messages(&self) -> Receiver<Message> {
        self.mqtt.messages()
    }

    pub fn parse(&self, message: &Message) -> Option<(u16, Event)> {
        let topic = message.topic.strip_prefix(&self.topic_prefix)?;
        let (proxy_id, topic) = topic.split_once('/')?;
        let event = match topic {
            "state" => Event::State(decode(message)?),
            "zigbee/notify" => Event::Notification(decode(message)?),
            _ => return None,
        };
        Some((proxy_id.parse().ok()?, event))
    }

    pub async fn join(&self, proxy_id: u16, duration: u8) -> Result<()> {
        let mut messages = self.mqtt.messages();
        let request = Request {
            op: Op::Join,
            duration: Some(duration),
            ..Request::default()
        };
        let seq = self.publish(proxy_id, request).await?;
        let reply = wait_for(&mut messages, |message| {
            self.parse_reply(message, proxy_id, seq)
        });
        tokio::time::timeout(REPLY_TIMEOUT, reply)
            .await
            .map_err(|_| "radio proxy did not reply in time")??
    }

    pub async fn remove(&self, proxy_id: u16, addr: &str) -> Result<()> {
        let request = Request {
            op: Op::Remove,
            addr: Some(addr),
            ..Request::default()
        };
        self.publish(proxy_id, request).await?;
        Ok(())
    }

    pub async fn send(&self, target: Target<'_>, frame: &[u8]) -> Result<u32> {
        let request = Request {
            op: Op::Send,
            addr: Some(target.addr),
            endpoint: Some(target.endpoint),
            cluster: Some(target.cluster),
            data: Some(hex::encode(frame)),
            ..Request::default()
        };
        self.publish(target.proxy_id, request).await
    }

    pub async fn exchange(
        &self,
        target: Target<'_>,
        command: u8,
        payload: &[u8],
        reply_command: u8,
    ) -> Result<Vec<u8>> {
        // Subscribe before publishing, or a fast reply is lost.
        let mut messages = self.mqtt.messages();
        let frame_seq = self.frame_seq.fetch_add(1, Ordering::Relaxed);
        let frame = zcl::general_command(frame_seq, command, payload);
        let seq = self.send(target, &frame).await?;
        let reply = wait_for(&mut messages, |message| {
            // `ok` only confirms delivery; the device's reply is a separate message.
            if let Some(Err(error)) = self.parse_reply(message, target.proxy_id, seq) {
                return Some(Err(error));
            }
            let data = self.parse_data(message, target)?;
            let frame = Frame::parse(&data)?;
            let is_reply = !frame.is_cluster_command
                && frame.seq == frame_seq
                && frame.command == reply_command;
            is_reply.then(|| Ok(frame.payload.to_vec()))
        });
        tokio::time::timeout(DEVICE_TIMEOUT, reply)
            .await
            .map_err(|_| "device did not reply in time")??
    }

    async fn publish(&self, proxy_id: u16, mut request: Request<'_>) -> Result<u32> {
        request.seq = self.seq.fetch_add(1, Ordering::Relaxed);
        self.mqtt
            .publish(Message {
                topic: format!("{}{proxy_id}/zigbee/req", self.topic_prefix),
                payload: serde_json::to_vec(&request)?,
            })
            .await?;
        Ok(request.seq)
    }

    fn parse_reply(&self, message: &Message, proxy_id: u16, seq: u32) -> Option<Result<()>> {
        let topic = message.topic.strip_prefix(&self.topic_prefix)?;
        if topic != format!("{proxy_id}/zigbee/res") {
            return None;
        }
        let reply: Reply = decode(message)?;
        (reply.seq == seq).then(|| {
            if reply.ok {
                Ok(())
            } else {
                Err(error_message(reply.error).into())
            }
        })
    }

    fn parse_data(&self, message: &Message, target: Target<'_>) -> Option<Vec<u8>> {
        let (proxy_id, Event::Notification(notification)) = self.parse(message)? else {
            return None;
        };
        match notification {
            Notification::Message {
                addr,
                endpoint,
                cluster,
                data,
            } if proxy_id == target.proxy_id
                && addr == target.addr
                && endpoint == target.endpoint
                && cluster == target.cluster =>
            {
                Some(data)
            }
            _ => None,
        }
    }
}

fn decode<T: DeserializeOwned>(message: &Message) -> Option<T> {
    serde_json::from_slice(&message.payload)
        .inspect_err(|error| tracing::warn!("invalid message on {}: {error}", message.topic))
        .ok()
}

async fn wait_for<T>(
    messages: &mut Receiver<Message>,
    mut find: impl FnMut(&Message) -> Option<T>,
) -> Result<T> {
    loop {
        match messages.recv().await {
            Ok(message) => {
                if let Some(found) = find(&message) {
                    return Ok(found);
                }
            }
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return Err("MQTT stopped".into()),
        }
    }
}
