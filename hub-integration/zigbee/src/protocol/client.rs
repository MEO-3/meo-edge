use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use super::frame::{self, Frame, READ, READ_REPLY, WRITE, WRITE_REPLY};
use super::{Attributes, EnumAttribute};
use crate::Result;
use crate::proxy::{Proxies, Target};

/// Reads and writes the attributes of devices.
pub struct Client {
    proxies: Arc<Proxies>,
    seq: AtomicU8,
}

impl Client {
    pub fn new(proxies: Arc<Proxies>) -> Self {
        Self {
            proxies,
            seq: AtomicU8::new(0),
        }
    }

    pub async fn read(&self, target: Target<'_>, ids: &[u16]) -> Result<Attributes> {
        let payload: Vec<u8> = ids.iter().flat_map(|id| id.to_le_bytes()).collect();
        let reply = self.request(target, READ, &payload, READ_REPLY).await?;
        Ok(Attributes(reply))
    }

    pub async fn write(&self, target: Target<'_>, attribute: &EnumAttribute) -> Result<()> {
        let payload = attribute.encode();
        let reply = self.request(target, WRITE, &payload, WRITE_REPLY).await?;
        if reply != [0] {
            return Err(format!("device refused to change attribute {:#06x}", attribute.id).into());
        }
        Ok(())
    }

    /// Tells a device that its command arrived, without waiting until it knows.
    pub async fn confirm(&self, source: Target<'_>, frame: &Frame<'_>) -> Result<()> {
        self.proxies
            .send(source, &frame.encode_confirmation())
            .await?;
        Ok(())
    }

    async fn request(
        &self,
        target: Target<'_>,
        command: u8,
        payload: &[u8],
        reply_command: u8,
    ) -> Result<Vec<u8>> {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed);
        let request = frame::encode_general(seq, command, payload);
        self.proxies
            .exchange(target, &request, |data| {
                let reply = Frame::parse(data)?;
                let is_reply =
                    !reply.is_cluster_command && reply.seq == seq && reply.command == reply_command;
                is_reply.then(|| reply.payload.to_vec())
            })
            .await
    }
}
