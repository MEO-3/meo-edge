use hub::Persistence;
use hub::entity::Device;
use hub_edge::store::Sqlite;
use uuid::Uuid;

#[test]
fn hub_id_survives_reopen() {
    let path = std::env::temp_dir().join(format!("meo-hub-{}.db", Uuid::new_v4()));
    let first = Sqlite::open(&path).unwrap().hub_id().unwrap();
    let second = Sqlite::open(&path).unwrap().hub_id().unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(first, second);
}

#[tokio::test]
async fn elm_ids_are_not_reused() {
    let path = std::env::temp_dir().join(format!("meo-hub-{}.db", Uuid::new_v4()));
    let db = Sqlite::open(&path).unwrap();
    let hub_id = db.hub_id().unwrap();
    let elm_id = db.next_elm_id().await.unwrap();
    assert_eq!(elm_id, 1);

    let device: Device = serde_json::from_value(serde_json::json!({
        "elmId": elm_id, "source": "native", "transportType": 1,
        "model": "test", "fwVersion": "1.0.0", "props": [], "acts": []
    }))
    .unwrap();
    db.upsert(device).await.unwrap();
    assert_eq!(db.get(elm_id).await.unwrap().unwrap().elm_id, elm_id);
    db.remove(elm_id).await.unwrap();
    assert!(db.get(elm_id).await.unwrap().is_none());

    let db = Sqlite::open(&path).unwrap();
    let next_elm_id = db.next_elm_id().await.unwrap();
    let same_hub_id = db.hub_id().unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(next_elm_id, 2);
    assert_eq!(same_hub_id, hub_id);
}

#[tokio::test]
async fn keeps_a_device_that_has_no_model_yet() {
    let path = std::env::temp_dir().join(format!("meo-hub-{}.db", Uuid::new_v4()));
    let db = Sqlite::open(&path).unwrap();
    let device = serde_json::json!({
        "elmId": 1, "name": null, "desc": null, "source": "zigbee", "transportType": 3,
        "macAddr": "a4c1380000000001", "manufacturer": "test", "model": null, "fwVersion": "0.0.0", "props": [], "acts": []
    });
    db.upsert(serde_json::from_value(device.clone()).unwrap())
        .await
        .unwrap();
    let saved = db.get(1).await.unwrap().unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(serde_json::to_value(saved).unwrap(), device);
}
