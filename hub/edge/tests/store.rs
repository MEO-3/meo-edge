use hub_edge::store::Sqlite;
use uuid::Uuid;

#[test]
fn hub_id_survives_reopen() {
    let path = std::env::temp_dir().join(format!("meo-edge-{}.db", Uuid::new_v4()));
    let first = Sqlite::open(&path).unwrap().hub_id().unwrap();
    let second = Sqlite::open(&path).unwrap().hub_id().unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(first, second);
}
