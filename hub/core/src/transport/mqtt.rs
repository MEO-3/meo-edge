pub mod types;

use futures_util::future::BoxFuture;
use tokio::sync::broadcast;

use crate::Result;
use types::Message;

/// Port of the edge's MQTT broker; devices expect the standard port.
pub const PORT: u16 = 1883;

/// The hub's side of an MQTT broker; each environment provides its own.
pub trait Mqtt: Send + Sync {
    /// Publishes `message` at most once; an error if no client is subscribed to its topic.
    fn publish(&self, message: Message) -> BoxFuture<'_, Result<()>>;

    /// Every message clients publish from now on.
    fn messages(&self) -> broadcast::Receiver<Message>;
}
