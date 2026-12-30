//! Replays frames recorded from a MOES 4-button scene switch, a Tuya TS004F.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::BoxFuture;
use hub::entity::{
    Device, DeviceEvent, DeviceInfo, DeviceProp, DeviceSource, DeviceTransport, HubInfo, HubType,
};
use hub::service::DeviceService;
use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;
use hub::{Addon, HubContext, Integration, Persistence, Result};
use hub_integration_zigbee::Zigbee;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::TryRecvError;
use tokio::time::{Instant, sleep, sleep_until};
use uuid::Uuid;

const ADDR: &str = "a4c1380000000001";
const PROXY: &str = "meo/v1/hub/00000000-0000-0000-0000-000000000000/proxy/1";
const PRESSES: &str = include_str!("data/ts004f-presses.jsonl");

// Without its first 2 bytes, the frame control and the sequence number.
const BASIC_REPLY: &str = "0104000042105f545a333030305f786162636b7131760000002003010000204105000042065453303034460700003003feff003000";

#[derive(Default)]
struct Memory {
    devices: Mutex<BTreeMap<u16, Device>>,
    last_elm_id: Mutex<u16>,
}

impl Persistence for Memory {
    fn list(&self) -> BoxFuture<'_, Result<Vec<Device>>> {
        let devices = self.devices.lock().unwrap().values().cloned().collect();
        Box::pin(async { Ok(devices) })
    }

    fn get(&self, elm_id: u16) -> BoxFuture<'_, Result<Option<Device>>> {
        let device = self.devices.lock().unwrap().get(&elm_id).cloned();
        Box::pin(async { Ok(device) })
    }

    fn next_elm_id(&self) -> BoxFuture<'_, Result<u16>> {
        let mut last = self.last_elm_id.lock().unwrap();
        *last += 1;
        let elm_id = *last;
        Box::pin(async move { Ok(elm_id) })
    }

    fn upsert(&self, device: Device) -> BoxFuture<'_, Result<()>> {
        self.devices.lock().unwrap().insert(device.elm_id, device);
        Box::pin(async { Ok(()) })
    }

    fn remove(&self, elm_id: u16) -> BoxFuture<'_, Result<()>> {
        self.devices.lock().unwrap().remove(&elm_id);
        Box::pin(async { Ok(()) })
    }
}

struct FakeProxy {
    messages: broadcast::Sender<Message>,
    requests: Mutex<Vec<Value>>,
    is_asleep: Mutex<bool>,
}

impl FakeProxy {
    fn send(&self, topic: &str, payload: &Value) {
        let _ = self.messages.send(Message {
            topic: format!("{PROXY}/{topic}"),
            payload: payload.to_string().into_bytes(),
        });
    }

    fn send_joined(&self) {
        self.send("zigbee/notify", &json!({"event": "joined", "addr": ADDR}));
    }

    fn send_frame(&self, endpoint: u8, cluster: u16, data: &str) {
        self.send(
            "zigbee/notify",
            &json!({
                "event": "message", "addr": ADDR,
                "endpoint": endpoint, "cluster": cluster, "data": data
            }),
        );
    }

    fn set_asleep(&self, is_asleep: bool) {
        *self.is_asleep.lock().unwrap() = is_asleep;
    }

    fn take_requests(&self) -> Vec<Value> {
        std::mem::take(&mut self.requests.lock().unwrap())
    }
}

impl Mqtt for FakeProxy {
    fn publish(&self, message: Message) -> BoxFuture<'_, Result<()>> {
        assert_eq!(message.topic, format!("{PROXY}/zigbee/req"));
        let mut request: Value = serde_json::from_slice(&message.payload).unwrap();
        let seq = request.as_object_mut().unwrap().remove("seq").unwrap();
        if request["op"] == 3 {
            if *self.is_asleep.lock().unwrap() {
                let error = json!({"seq": seq, "ok": false, "error": 3});
                self.send("zigbee/res", &error);
                return Box::pin(async { Ok(()) });
            }
            let frame = request["data"].as_str().unwrap();
            let (control, frame_seq, command) = (&frame[..2], &frame[2..4], &frame[4..6]);
            match (control, command) {
                ("10", "00") => self.send_frame(1, 0, &format!("18{frame_seq}{BASIC_REPLY}")),
                ("10", "02") => self.send_frame(1, 6, &format!("18{frame_seq}0400")),
                _ => {}
            }
        }
        self.send("zigbee/res", &json!({"seq": seq, "ok": true}));
        self.requests.lock().unwrap().push(request);
        Box::pin(async { Ok(()) })
    }

    fn messages(&self) -> broadcast::Receiver<Message> {
        self.messages.subscribe()
    }
}

struct Setup {
    zigbee: Arc<Zigbee>,
    proxy: Arc<FakeProxy>,
    devices: DeviceService,
}

impl Setup {
    async fn new() -> Self {
        let proxy = Arc::new(FakeProxy {
            messages: broadcast::channel(256).0,
            requests: Mutex::default(),
            is_asleep: Mutex::default(),
        });
        let devices = DeviceService::new(Arc::new(Memory::default()));
        let context = HubContext {
            info: HubInfo {
                id: Uuid::nil(),
                hub_type: HubType::Virtual,
            },
            devices: devices.clone(),
            ble: None,
            mqtt: Some(proxy.clone()),
        };
        let zigbee = Arc::new(Zigbee::new(&context).unwrap());
        let worker = zigbee.clone();
        tokio::spawn(async move { worker.run().await });
        settle().await;
        proxy.send("state", &json!({"online": true, "radios": ["zigbee"]}));
        settle().await;
        Self {
            zigbee,
            proxy,
            devices,
        }
    }

    async fn join(&self, duration: u8) -> Result<Value> {
        self.zigbee
            .call("join", json!({ "duration": duration }))
            .await
    }

    async fn only_device(&self) -> Device {
        let mut devices = self.devices.list().await.unwrap();
        assert_eq!(devices.len(), 1);
        devices.remove(0)
    }

    async fn insert_switch(&self) -> Device {
        let device = Device {
            elm_id: self.devices.next_elm_id().await.unwrap(),
            name: Some("Bedside".into()),
            desc: None,
            source: DeviceSource::Zigbee,
            transport_type: DeviceTransport::Zigbee,
            info: DeviceInfo {
                mac_addr: Some(ADDR.into()),
                manufacturer: Some("_TZ3000_xabckq1v".into()),
                model: Some("TS004F".into()),
                fw_version: "0.0.0".into(),
                props: vec![DeviceProp::BUTTON; 4],
                acts: Vec::new(),
            },
        };
        self.devices.insert(device.clone()).await.unwrap();
        device
    }
}

async fn settle() {
    sleep(Duration::from_millis(1)).await;
}

#[tokio::test(start_paused = true)]
async fn is_added_with_four_buttons() {
    let setup = Setup::new().await;
    setup.join(180).await.unwrap();
    setup.proxy.send_joined();
    settle().await;

    let device = setup.only_device().await;
    assert_eq!(device.elm_id, 1);
    assert_eq!(device.source, DeviceSource::Zigbee);
    assert_eq!(device.info.mac_addr.as_deref(), Some(ADDR));
    assert_eq!(device.info.model.as_deref(), Some("TS004F"));
    assert_eq!(device.info.props, [DeviceProp::BUTTON; 4]);
    assert_eq!(
        setup.proxy.take_requests(),
        [
            json!({"op": 1, "duration": 180}),
            json!({"op": 3, "addr": ADDR, "endpoint": 1, "cluster": 0,
                "data": "10000004000000010005000700feff"}),
            json!({"op": 3, "addr": ADDR, "endpoint": 1, "cluster": 6, "data": "10010204803001"}),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn reports_each_recorded_press_once() {
    #[derive(Deserialize)]
    struct Recorded {
        ms: u64,
        message: Value,
    }

    let setup = Setup::new().await;
    let device = setup.insert_switch().await;
    let mut events = setup.devices.events();
    let start = Instant::now();
    for line in PRESSES.lines() {
        let recorded: Recorded = serde_json::from_str(line).unwrap();
        sleep_until(start + Duration::from_millis(recorded.ms)).await;
        setup.proxy.send("zigbee/notify", &recorded.message);
    }
    settle().await;

    let mut presses = Vec::new();
    loop {
        match events.try_recv() {
            Ok(DeviceEvent::Notify {
                elm_id,
                prop,
                value,
            }) => {
                assert_eq!(elm_id, device.elm_id);
                presses.push((prop + 1, value));
            }
            Ok(DeviceEvent::Changed) => panic!("the device did not change"),
            Err(TryRecvError::Empty) => break,
            Err(error) => panic!("{error}"),
        }
    }
    let (single, double, long) = (1, 2, 3);
    assert_eq!(
        presses,
        [
            (1, single),
            (2, single),
            (4, single),
            (4, single),
            (1, long),
            (1, double),
            (4, single),
            (4, double),
            (4, single),
            (1, long),
            (1, double),
            (4, single),
            (4, single),
            (4, single),
        ]
    );
    let first_reply = json!({"op": 3, "addr": ADDR, "endpoint": 1, "cluster": 6,
        "data": "18310bfd00"});
    assert_eq!(setup.proxy.take_requests()[0], first_reply);
}

#[tokio::test(start_paused = true)]
async fn is_ignored_while_joining_is_closed() {
    let setup = Setup::new().await;
    setup.proxy.send_joined();
    settle().await;
    setup.join(180).await.unwrap();
    setup.join(0).await.unwrap();
    setup.proxy.send_joined();
    settle().await;
    setup.join(180).await.unwrap();
    sleep(Duration::from_secs(181)).await;
    setup.proxy.send_joined();
    settle().await;
    assert!(setup.devices.list().await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn is_set_up_when_it_wakes_up() {
    let setup = Setup::new().await;
    setup.join(180).await.unwrap();
    setup.proxy.set_asleep(true);
    setup.proxy.send_joined();
    settle().await;
    assert_eq!(setup.only_device().await.info.model, None);

    setup.proxy.set_asleep(false);
    setup.join(0).await.unwrap();
    setup.proxy.send_frame(1, 6, "0131fd00");
    settle().await;
    let device = setup.only_device().await;
    assert_eq!(device.info.model.as_deref(), Some("TS004F"));
}

#[tokio::test(start_paused = true)]
async fn keeps_its_id_and_name_when_it_joins_again() {
    let setup = Setup::new().await;
    let known = setup.insert_switch().await;
    setup.proxy.send_joined();
    settle().await;
    assert_eq!(setup.proxy.take_requests(), [] as [Value; 0]);

    setup.join(180).await.unwrap();
    setup.proxy.send_joined();
    settle().await;
    setup.proxy.send_joined();
    settle().await;
    assert_eq!(setup.proxy.take_requests().len(), 3);
    let device = setup.only_device().await;
    assert_eq!((device.elm_id, device.name), (known.elm_id, known.name));
}

#[tokio::test(start_paused = true)]
async fn is_removed_from_the_hub_and_the_network() {
    let setup = Setup::new().await;
    let device = setup.insert_switch().await;
    let input = json!({"elmId": device.elm_id});
    setup.zigbee.call("remove", input.clone()).await.unwrap();
    assert!(setup.devices.list().await.unwrap().is_empty());
    assert_eq!(
        setup.proxy.take_requests(),
        [json!({"op": 2, "addr": ADDR})]
    );
    assert!(setup.zigbee.call("remove", input).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn joining_needs_a_proxy_that_is_online() {
    let setup = Setup::new().await;
    assert!(setup.join(255).await.is_err());
    setup.proxy.send("state", &json!({"online": false}));
    settle().await;
    assert!(setup.join(180).await.is_err());
    setup.join(0).await.unwrap();
}
