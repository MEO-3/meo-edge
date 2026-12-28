use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;
use hub_virtual::transport::mqtt::MqttClient;
use serde::Deserialize;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

const BROKER_VAR: &str = "MQTT_BROKER";

#[derive(Deserialize)]
struct ProxyState {
    online: bool,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> hub::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let id: Uuid = std::env::args()
        .nth(1)
        .ok_or("usage: virtual-node <id>")?
        .parse()?;
    tracing::info!("node {id} started");

    if let Ok(broker) = std::env::var(BROKER_VAR) {
        let (host, port) = broker
            .rsplit_once(':')
            .ok_or_else(|| format!("{BROKER_VAR} must be host:port, not {broker}"))?;
        let proxies = format!("meo/v1/node/{id}/proxy/");
        let topics = ["state", "zigbee/res", "zigbee/event"]
            .map(|topic| format!("{proxies}+/{topic}"))
            .to_vec();
        let mqtt = MqttClient::connect(id, host, port.parse()?, topics);
        tokio::spawn(log_proxies(id, proxies, mqtt.messages()));
    } else {
        tracing::warn!("{BROKER_VAR} is not set; MQTT is off");
    }

    // Run until virtual-hostd closes stdin.
    tokio::io::copy(&mut tokio::io::stdin(), &mut tokio::io::sink()).await?;
    tracing::info!("node {id} stopped");
    Ok(())
}

/// Logs when a proxy goes online or offline.
async fn log_proxies(id: Uuid, proxies: String, mut messages: Receiver<Message>) {
    loop {
        let message = match messages.recv().await {
            Ok(message) => message,
            Err(RecvError::Lagged(missed)) => {
                tracing::warn!("node {id}: missed {missed} messages");
                continue;
            }
            Err(RecvError::Closed) => return,
        };
        let Some(proxy_id) = message
            .topic
            .strip_prefix(&proxies)
            .and_then(|topic| topic.strip_suffix("/state"))
        else {
            continue;
        };
        match serde_json::from_slice::<ProxyState>(&message.payload) {
            Ok(state) => {
                let status = if state.online { "online" } else { "offline" };
                tracing::info!("node {id}: proxy {proxy_id} is {status}");
            }
            Err(e) => tracing::warn!("node {id}: invalid state from proxy {proxy_id}: {e}"),
        }
    }
}
