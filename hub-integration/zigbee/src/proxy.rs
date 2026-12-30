mod link;
mod message;

use std::collections::HashSet;
use std::fmt::Display;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::join_all;
use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

use crate::Result;
use link::Link;
use message::{Event, Op, Request, State};

pub use message::Notification;

const PROXY_TIMEOUT: Duration = Duration::from_secs(5);
const DEVICE_TIMEOUT: Duration = Duration::from_secs(10);

/// The radio proxies of a hub. They carry frames without knowing what is in them.
pub struct Proxies {
    link: Link,
    online: Mutex<HashSet<u16>>,
}

/// A cluster on a device, and the proxy that reaches it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Target<'a> {
    pub proxy_id: u16,
    pub addr: &'a str,
    pub endpoint: u8,
    pub cluster: u16,
}

impl Proxies {
    pub fn new(hub_id: impl Display, mqtt: Arc<dyn Mqtt>) -> Self {
        Self {
            link: Link::new(hub_id, mqtt),
            online: Mutex::default(),
        }
    }

    pub fn subscribe(&self) -> Receiver<Message> {
        self.link.subscribe()
    }

    /// Waits for the next notification, and keeps track of which proxies are online meanwhile.
    pub async fn next(&self, messages: &mut Receiver<Message>) -> Result<(u16, Notification)> {
        loop {
            let message = receive(messages).await?;
            match self.link.parse_event(&message) {
                Some((proxy_id, Event::State(state))) => self.set_state(proxy_id, &state),
                Some((proxy_id, Event::Notification(notification))) => {
                    return Ok((proxy_id, notification));
                }
                None => {}
            }
        }
    }

    /// Lets devices join for `duration` seconds; `0` stops it. Returns whether any proxy did it.
    pub async fn set_joining(&self, duration: u8) -> bool {
        let requests = self.online_ids().into_iter().map(async |proxy_id| {
            self.set_proxy_joining(proxy_id, duration)
                .await
                .inspect_err(|error| tracing::warn!("cannot set joining on {proxy_id}: {error}"))
                .is_ok()
        });
        join_all(requests).await.contains(&true)
    }

    /// Asks the proxies to remove a device from their network, without waiting for that.
    pub async fn remove_device(&self, addr: &str) {
        // The hub doesn't store which proxy a device is on. The others reply "unknown device".
        for proxy_id in self.online_ids() {
            let request = Request {
                op: Op::Remove,
                addr: Some(addr),
                ..Request::default()
            };
            if let Err(error) = self.link.publish(proxy_id, request).await {
                tracing::warn!("cannot remove {addr} from proxy {proxy_id}: {error}");
            }
        }
    }

    /// Sends a frame without waiting until it arrives. Returns the `seq` of the request.
    pub async fn send(&self, target: Target<'_>, frame: &[u8]) -> Result<u32> {
        let request = Request {
            op: Op::Send,
            addr: Some(target.addr),
            endpoint: Some(target.endpoint),
            cluster: Some(target.cluster),
            data: Some(hex::encode(frame)),
            ..Request::default()
        };
        self.link.publish(target.proxy_id, request).await
    }

    /// Sends a frame and waits for the first frame back that `parse_reply` accepts.
    pub async fn exchange<T>(
        &self,
        target: Target<'_>,
        frame: &[u8],
        parse_reply: impl Fn(&[u8]) -> Option<T>,
    ) -> Result<T> {
        // Subscribe before publishing, or a fast reply is lost.
        let mut messages = self.link.subscribe();
        let seq = self.send(target, frame).await?;
        let reply = async {
            loop {
                let message = receive(&mut messages).await?;
                // `ok` only confirms delivery; the device's reply is a separate message.
                if let Some(result) = self.link.parse_reply(&message, target.proxy_id, seq) {
                    result?;
                }
                let data = self.parse_frame(&message, target);
                if let Some(reply) = data.and_then(|data| parse_reply(&data)) {
                    return Ok(reply);
                }
            }
        };
        tokio::time::timeout(DEVICE_TIMEOUT, reply)
            .await
            .map_err(|_| "device did not reply in time")?
    }

    async fn set_proxy_joining(&self, proxy_id: u16, duration: u8) -> Result<()> {
        let mut messages = self.link.subscribe();
        let request = Request {
            op: Op::Join,
            duration: Some(duration),
            ..Request::default()
        };
        let seq = self.link.publish(proxy_id, request).await?;
        let reply = async {
            loop {
                let message = receive(&mut messages).await?;
                if let Some(result) = self.link.parse_reply(&message, proxy_id, seq) {
                    return result;
                }
            }
        };
        tokio::time::timeout(PROXY_TIMEOUT, reply)
            .await
            .map_err(|_| "radio proxy did not reply in time")?
    }

    fn parse_frame(&self, message: &Message, target: Target<'_>) -> Option<Vec<u8>> {
        let (proxy_id, Event::Notification(notification)) = self.link.parse_event(message)? else {
            return None;
        };
        let Notification::Message {
            addr,
            endpoint,
            cluster,
            data,
        } = notification
        else {
            return None;
        };
        let source = Target {
            proxy_id,
            addr: &addr,
            endpoint,
            cluster,
        };
        (source == target).then_some(data)
    }

    fn set_state(&self, proxy_id: u16, state: &State) {
        if state.online && state.radios.iter().any(|radio| radio == "zigbee") {
            self.online().insert(proxy_id);
        } else {
            self.online().remove(&proxy_id);
        }
    }

    fn online_ids(&self) -> Vec<u16> {
        self.online().iter().copied().collect()
    }

    fn online(&self) -> MutexGuard<'_, HashSet<u16>> {
        self.online.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

async fn receive(messages: &mut Receiver<Message>) -> Result<Message> {
    loop {
        match messages.recv().await {
            Ok(message) => return Ok(message),
            Err(RecvError::Lagged(missed)) => tracing::warn!("missed {missed} messages"),
            Err(RecvError::Closed) => return Err("MQTT stopped".into()),
        }
    }
}
