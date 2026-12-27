use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

const MQTT_CONF_FILE: &str = "mqtt.toml";
const PROXY_USERNAME: &str = "proxy";
const PASSWORD_LENGTH: usize = 16;

#[derive(Clone, Serialize, Deserialize)]
pub struct MqttConf {
    pub username: String,
    pub password: String,
}

impl MqttConf {
    pub fn init(data_dir: &Path) -> hub::Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(data_dir.join(MQTT_CONF_FILE));
        match file {
            Ok(mut file) => {
                let mut password = Uuid::new_v4().simple().to_string();
                password.truncate(PASSWORD_LENGTH);
                let conf = Self {
                    username: PROXY_USERNAME.into(),
                    password,
                };
                file.write_all(toml::to_string(&conf)?.as_bytes())?;
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
        Self::read(data_dir)
    }

    pub fn read(data_dir: &Path) -> hub::Result<Self> {
        let path = data_dir.join(MQTT_CONF_FILE);
        let text = std::fs::read_to_string(&path).map_err(|e| {
            format!(
                "cannot read {}: {e}; run `virtual-hostd init`",
                path.display()
            )
        })?;
        let conf: Self =
            toml::from_str(&text).map_err(|e| format!("invalid {}: {e}", path.display()))?;
        if conf.username.is_empty() || conf.password.is_empty() {
            return Err(format!("empty username or password in {}", path.display()).into());
        }
        Ok(conf)
    }
}
