use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::future::BoxFuture;
use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;
use rumqttc::{AsyncClient, Event, EventLoop, MqttOptions, Packet, QoS, SubscribeFilter};
use tokio::sync::broadcast;
use uuid::Uuid;

const RECONNECT_DELAY: Duration = Duration::from_secs(1);
const REQUESTS: usize = 64;
const BACKLOG: usize = 256;

pub struct MqttClient {
    client: AsyncClient,
    messages: broadcast::Sender<Message>,
    is_connected: Arc<AtomicBool>,
}

impl MqttClient {
    #[must_use]
    pub fn connect(node_id: Uuid, host: &str, port: u16, topics: Vec<String>) -> Self {
        let options = MqttOptions::new(node_id, host, port);
        let (client, events) = AsyncClient::new(options, REQUESTS);
        let (messages, _) = broadcast::channel(BACKLOG);
        let is_connected = Arc::new(AtomicBool::new(false));
        tokio::spawn(run(
            events,
            client.clone(),
            topics,
            messages.clone(),
            is_connected.clone(),
        ));
        Self {
            client,
            messages,
            is_connected,
        }
    }
}

impl Mqtt for MqttClient {
    fn publish(&self, message: Message) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(async move {
            // Otherwise it would be queued, and sent late after a reconnect.
            if !self.is_connected.load(Ordering::Relaxed) {
                return Err("not connected to the broker".into());
            }
            self.client
                .publish(message.topic, QoS::AtMostOnce, false, message.payload)
                .await?;
            Ok(())
        })
    }

    fn messages(&self) -> broadcast::Receiver<Message> {
        self.messages.subscribe()
    }
}

async fn run(
    mut events: EventLoop,
    client: AsyncClient,
    topics: Vec<String>,
    messages: broadcast::Sender<Message>,
    is_connected: Arc<AtomicBool>,
) {
    loop {
        match events.poll().await {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                tracing::info!("connected to the broker");
                // The broker forgets subscriptions when the connection is lost.
                let filters = topics
                    .iter()
                    .map(|topic| SubscribeFilter::new(topic.clone(), QoS::AtMostOnce));
                if let Err(e) = client.try_subscribe_many(filters) {
                    tracing::error!("cannot subscribe: {e}");
                }
                is_connected.store(true, Ordering::Relaxed);
            }
            Ok(Event::Incoming(Packet::Publish(publish))) => {
                // Fails only when nothing is listening.
                let _ = messages.send(Message {
                    topic: publish.topic,
                    payload: publish.payload.to_vec(),
                });
            }
            Ok(_) => {}
            Err(e) => {
                is_connected.store(false, Ordering::Relaxed);
                tracing::warn!("no connection to the broker: {e}");
                tokio::time::sleep(RECONNECT_DELAY).await;
            }
        }
    }
}
