use std::time::Duration;

use tokio::time::Instant;

use crate::zcl::{self, Frame};

const ON_OFF: u16 = 6;
const TUYA_PRESS: u8 = 0xfd;

// Copies of one press share a sequence number; a TS004F sent them for up to 2.2 s.
const REPEAT_TIME: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
pub struct Press {
    pub prop: u8,
    pub value: i16,
    seq: u8,
}

impl Press {
    pub fn parse(endpoint: u8, cluster: u16, data: &[u8]) -> Option<Self> {
        let frame = Frame::parse(data)?;
        let is_press = cluster == ON_OFF && frame.is_cluster_command && frame.command == TUYA_PRESS;
        match frame.payload {
            [kind @ 0..=2, ..] if is_press => Some(Self {
                // Button 1 is endpoint 1.
                prop: endpoint.checked_sub(1)?,
                // Tuya counts single, double, long from 0, and `PropType::Button` from 1.
                value: i16::from(*kind) + 1,
                seq: frame.seq,
            }),
            _ => None,
        }
    }

    pub fn reply(self) -> Vec<u8> {
        zcl::default_reply(self.seq, TUYA_PRESS)
    }
}

#[derive(Default)]
pub struct RecentPresses(Vec<(String, u8, u8, Instant)>);

impl RecentPresses {
    pub fn is_new(&mut self, addr: &str, press: Press) -> bool {
        self.0.retain(|(.., at)| at.elapsed() < REPEAT_TIME);
        let is_repeated = self.0.iter().any(|(seen_addr, prop, seq, _)| {
            seen_addr == addr && *prop == press.prop && *seq == press.seq
        });
        if !is_repeated {
            self.0
                .push((addr.to_string(), press.prop, press.seq, Instant::now()));
        }
        !is_repeated
    }
}
