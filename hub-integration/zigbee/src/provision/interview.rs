use crate::devices::Identity;
use crate::protocol::{Client, basic};
use crate::proxy::Target;
use crate::vendor::tuya;
use crate::{Result, product};

/// Asks a device what it is, and writes the settings that its product needs.
pub async fn run(client: &Client, proxy_id: u16, addr: &str) -> Result<Identity> {
    let target = Target {
        proxy_id,
        addr,
        endpoint: 1,
        cluster: basic::CLUSTER,
    };
    let attributes = client.read(target, &tuya::FIRST_READ).await?;
    let manufacturer = attributes.text(basic::MANUFACTURER).unwrap_or_default();
    let model = attributes
        .text(basic::MODEL)
        .ok_or("device did not tell its model")?;

    let Some(product) = product::find(&manufacturer, &model) else {
        tracing::warn!("{addr} is not supported: {model} by {manufacturer}");
        return Ok(Identity {
            manufacturer,
            model,
            props: Vec::new(),
        });
    };
    for setting in product.settings {
        let target = Target {
            cluster: setting.cluster,
            ..target
        };
        client.write(target, setting).await?;
    }
    Ok(Identity {
        manufacturer,
        model,
        props: product.device_props(),
    })
}
