use std::net::SocketAddr;

use async_trait::async_trait;
use futures_util::future::BoxFuture;
use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;
use rmqtt::context::ServerContext;
use rmqtt::hook::{Handler, HookResult, Parameter, ReturnType, Type};
use rmqtt::net::Builder;
use rmqtt::server::MqttServer;
use rmqtt::types::{CodecPublish, From, Id, QoS};
use tokio::sync::broadcast;

// Messages a slow receiver can fall behind by before it misses some.
const BACKLOG: usize = 256;

/// The edge's MQTT broker, and the hub's in-process link to its clients.
pub struct Broker {
    scx: ServerContext,
    messages: broadcast::Sender<Message>,
}

impl Broker {
    pub async fn new() -> Self {
        let scx = ServerContext::new().build().await;
        let (messages, _) = broadcast::channel(BACKLOG);
        let hooks = scx.extends.hook_mgr().register();
        hooks
            .add(Type::MessagePublish, Box::new(Forward(messages.clone())))
            .await;
        hooks.start().await;
        Self { scx, messages }
    }

    /// Runs the broker on `addr` until it stops.
    ///
    /// # Errors
    ///
    /// Returns an error if the broker fails to bind, or stops with an error.
    pub async fn serve(&self, addr: SocketAddr) -> hub::Result<()> {
        MqttServer::new(self.scx.clone())
            .listener(Builder::new().name("tcp").laddr(addr).bind()?.tcp()?)
            .build()
            .run()
            .await?;
        Ok(())
    }
}

impl Mqtt for Broker {
    fn publish(&self, message: Message) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(async move {
            let topic = message.topic.clone();
            let publish = CodecPublish {
                dup: false,
                retain: false,
                // At most once: a redelivered request would run an action twice.
                qos: QoS::AtMostOnce,
                topic: message.topic.into(),
                packet_id: None,
                payload: message.payload.into(),
                properties: None,
            };
            let from = From::from_system(Id::from(self.scx.node.id(), "hub".into()));
            let shared = self.scx.extends.shared().await;
            match shared.forwards(None, from, publish.into()).await {
                Ok(0) => Err(format!("no client is subscribed to {topic}").into()),
                Ok(_) => Ok(()),
                Err(_) => Err(format!("message to {topic} was not delivered").into()),
            }
        })
    }

    fn messages(&self) -> broadcast::Receiver<Message> {
        self.messages.subscribe()
    }
}

/// Passes the messages clients publish on to the hub.
struct Forward(broadcast::Sender<Message>);

#[async_trait]
impl Handler for Forward {
    async fn hook(&self, param: &Parameter, acc: Option<HookResult>) -> ReturnType {
        if let Parameter::MessagePublish(_, _, publish) = param {
            // Fails only when nothing is listening.
            let _ = self.0.send(Message {
                topic: publish.topic.to_string(),
                payload: publish.payload.to_vec(),
            });
        }
        (true, acc)
    }
}
