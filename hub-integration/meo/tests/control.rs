use std::sync::{Arc, Mutex};

use futures_util::future::BoxFuture;
use hub::entity::{Device, DeviceInfo, DeviceSource, DeviceTransport};
use hub::service::DeviceService;
use hub::transport::mqtt::Mqtt;
use hub::transport::mqtt::types::Message;
use hub::{Persistence, Result};
use hub_integration_meo::Controller;
use tokio::sync::broadcast;

/// Storage holding one device.
struct OneDevice(Device);

impl Persistence for OneDevice {
    fn list(&self) -> BoxFuture<'_, Result<Vec<Device>>> {
        unimplemented!()
    }

    fn get(&self, elm_id: u16) -> BoxFuture<'_, Result<Option<Device>>> {
        let device = (elm_id == self.0.elm_id).then(|| self.0.clone());
        Box::pin(async { Ok(device) })
    }

    fn next_elm_id(&self) -> BoxFuture<'_, Result<u16>> {
        unimplemented!()
    }

    fn upsert(&self, _: Device) -> BoxFuture<'_, Result<()>> {
        unimplemented!()
    }

    fn remove(&self, _: u16) -> BoxFuture<'_, Result<()>> {
        unimplemented!()
    }
}

const ELM_ID: u16 = 7;

/// A broker that records requests and answers each with `replies`.
struct FakeBroker {
    messages: broadcast::Sender<Message>,
    replies: &'static [(&'static str, &'static str)],
    requests: Mutex<Vec<(String, String)>>,
}

impl Mqtt for FakeBroker {
    fn publish(&self, message: Message) -> BoxFuture<'_, Result<()>> {
        let payload = String::from_utf8(message.payload).unwrap();
        self.requests.lock().unwrap().push((message.topic, payload));
        for (topic, payload) in self.replies {
            let _ = self.messages.send(Message {
                topic: (*topic).into(),
                payload: payload.as_bytes().to_vec(),
            });
        }
        Box::pin(async { Ok(()) })
    }

    fn messages(&self) -> broadcast::Receiver<Message> {
        self.messages.subscribe()
    }
}

/// A controller for one device with id [`ELM_ID`]; its first request has `seq` 0.
fn setup(replies: &'static [(&'static str, &'static str)]) -> (Controller, Arc<FakeBroker>) {
    let device = Device {
        elm_id: ELM_ID,
        name: None,
        desc: None,
        source: DeviceSource::Native,
        transport_type: DeviceTransport::Lan,
        info: DeviceInfo {
            mac_addr: Some("AA:BB:0C:dd:EE:01".into()),
            manufacturer: None,
            model: Some("test".into()),
            fw_version: "1.0.0".into(),
            props: Vec::new(),
            acts: Vec::new(),
        },
    };
    let broker = Arc::new(FakeBroker {
        messages: broadcast::channel(8).0,
        replies,
        requests: Mutex::default(),
    });
    let devices = DeviceService::new(Arc::new(OneDevice(device)));
    let controller = Controller::new(devices, Some(broker.clone()));
    (controller, broker)
}

#[tokio::test]
async fn write_request_matches_the_spec() {
    let (controller, broker) = setup(&[("meo/v1/elm/7/res", r#"{"seq":0,"ok":true,"value":1}"#)]);
    assert_eq!(controller.write(ELM_ID, 0, 1).await.unwrap(), 1);
    assert_eq!(
        *broker.requests.lock().unwrap(),
        [(
            "meo/v1/elm/7/req".to_string(),
            r#"{"seq":0,"op":2,"prop":0,"value":1}"#.to_string()
        )]
    );
}

#[tokio::test]
async fn takes_only_its_own_reply() {
    let (controller, _) = setup(&[
        ("meo/v1/elm/8/res", r#"{"seq":0,"ok":true,"value":1}"#),
        ("meo/v1/elm/7/res", r#"{"seq":9,"ok":true,"value":2}"#),
        ("meo/v1/elm/7/res", "not json"),
        ("meo/v1/elm/7/res", r#"{"seq":0,"ok":true,"value":3}"#),
    ]);
    assert_eq!(controller.read(ELM_ID, 0).await.unwrap(), 3);
}

#[tokio::test]
async fn device_error_is_returned() {
    let (controller, _) = setup(&[("meo/v1/elm/7/res", r#"{"seq":0,"ok":false,"error":4}"#)]);
    let error = controller.read(ELM_ID, 0).await.unwrap_err();
    assert_eq!(error.to_string(), "prop does not support this operation");
}
