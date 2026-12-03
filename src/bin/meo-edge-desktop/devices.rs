use std::sync::Arc;

use meo_edge::define::Capability;
use meo_edge::entity::Device;
use meo_edge::service::{Result, Services};
use slint::{ComponentHandle, Image, ModelRc, VecModel, Weak};
use tokio::runtime::Handle;
use uuid::Uuid;

use crate::{AppWindow, CapItem, ControlGroup, ControlKind, DeviceItem, Devices};

/// Wires the devices page to the device registry and loads the list.
pub fn bind(ui: &AppWindow, runtime: &Handle, services: &Arc<Services>) {
    let devices = ui.global::<Devices>();

    devices.on_refresh({
        let (ui, runtime, services) = (ui.as_weak(), runtime.clone(), services.clone());
        move || {
            runtime.spawn(load(ui.clone(), services.clone()));
        }
    });

    devices.on_update({
        let (ui, runtime, services) = (ui.as_weak(), runtime.clone(), services.clone());
        move |id, name, desc| {
            let (ui, services) = (ui.clone(), services.clone());
            let (id, name, desc) = (id.to_string(), name.to_string(), desc.to_string());
            runtime.spawn(async move {
                let result = update(&services, &id, &name, &desc).await;
                finish(ui, services, result).await;
            });
        }
    });

    devices.on_remove({
        let (ui, runtime, services) = (ui.as_weak(), runtime.clone(), services.clone());
        move |id| {
            let (ui, services) = (ui.clone(), services.clone());
            let id = id.to_string();
            runtime.spawn(async move {
                let result = remove(&services, &id).await;
                finish(ui, services, result).await;
            });
        }
    });

    runtime.spawn(load(ui.as_weak(), services.clone()));
}

async fn load(ui: Weak<AppWindow>, services: Arc<Services>) {
    let result = services
        .devices
        .list()
        .await
        .map_err(|error| error.to_string());
    let _ = ui.upgrade_in_event_loop(move |ui| {
        let devices = ui.global::<Devices>();
        match result {
            Ok(mut list) => {
                list.sort_by(|a, b| display_name(a).cmp(display_name(b)));
                let items: Vec<DeviceItem> = list.iter().map(item).collect();
                // Keep the open page on its device, or close it if the device is gone.
                if devices.get_has_current() {
                    let id = devices.get_current().id;
                    match items.iter().find(|item| item.id == id) {
                        Some(item) => devices.set_current(item.clone()),
                        None => devices.set_has_current(false),
                    }
                }
                devices.set_items(ModelRc::new(VecModel::from(items)));
                devices.set_error("".into());
            }
            Err(error) => devices.set_error(error.into()),
        }
    });
}

// Shows a failed change on the page, or reloads the list after a successful one.
async fn finish(ui: Weak<AppWindow>, services: Arc<Services>, result: Result<()>) {
    match result {
        Ok(()) => load(ui, services).await,
        Err(error) => {
            let error = error.to_string();
            let _ = ui.upgrade_in_event_loop(move |ui| {
                ui.global::<Devices>().set_error(error.into());
            });
        }
    }
}

async fn update(services: &Services, id: &str, name: &str, desc: &str) -> Result<()> {
    let Some(mut device) = services.devices.get(id.parse::<Uuid>()?).await? else {
        return Err("This device no longer exists.".into());
    };
    // An empty name, or the model itself, leaves the device showing its model.
    let name = name.trim();
    device.name = (!name.is_empty() && name != device.info.model).then(|| name.to_string());
    let desc = desc.trim();
    device.desc = (!desc.is_empty()).then(|| desc.to_string());
    services.devices.insert(device).await
}

async fn remove(services: &Services, id: &str) -> Result<()> {
    services.devices.remove(id.parse::<Uuid>()?).await
}

fn item(device: &Device) -> DeviceItem {
    let caps = &device.info.caps;
    let readings: Vec<CapItem> = numbered(caps)
        .into_iter()
        .filter_map(|(cap, label)| match view(cap) {
            CapView::Reading { unit } => Some(CapItem {
                label: label.into(),
                icon: icon(cap),
                unit: unit.into(),
            }),
            CapView::Control { .. } => None,
        })
        .collect();
    let (left, right) = columns(controls(caps));
    DeviceItem {
        id: device.dev_id.to_string().into(),
        name: display_name(device).into(),
        model: device.info.model.as_str().into(),
        mac: device
            .info
            .mac_addr
            .as_deref()
            .map_or_else(|| "Unknown".to_string(), mac_label)
            .into(),
        firmware: device.info.fw_version.as_str().into(),
        desc: device.desc.as_deref().unwrap_or_default().into(),
        caps: ModelRc::new(VecModel::from(
            numbered(caps)
                .into_iter()
                .map(|(cap, label)| CapItem {
                    label: label.into(),
                    icon: icon(cap),
                    unit: "".into(),
                })
                .collect::<Vec<_>>(),
        )),
        readings: ModelRc::new(VecModel::from(readings)),
        left_controls: ModelRc::new(VecModel::from(left)),
        right_controls: ModelRc::new(VecModel::from(right)),
    }
}

// Shows a bare 12-digit hex MAC address as AA:BB:CC:DD:EE:FF; anything else as given.
fn mac_label(mac: &str) -> String {
    if mac.len() != 12 || !mac.chars().all(|c| c.is_ascii_hexdigit()) {
        return mac.to_string();
    }
    mac.to_ascii_uppercase()
        .as_bytes()
        .chunks(2)
        .map(|pair| String::from_utf8_lossy(pair).into_owned())
        .collect::<Vec<_>>()
        .join(":")
}

// Unnamed devices show their model.
fn display_name(device: &Device) -> &str {
    device.name.as_deref().unwrap_or(&device.info.model)
}

// Labels each capability; repeated types are numbered in declaration order: Speed 1, Speed 2, ...
fn numbered(caps: &[Capability]) -> Vec<(Capability, String)> {
    caps.iter()
        .enumerate()
        .map(|(idx, &cap)| {
            let label = capability_label(cap);
            if caps.iter().filter(|&&other| other == cap).count() > 1 {
                let nth = caps[..=idx].iter().filter(|&&other| other == cap).count();
                (cap, format!("{label} {nth}"))
            } else {
                (cap, label.to_string())
            }
        })
        .collect()
}

// One group per writable type, in order of first appearance.
fn controls(caps: &[Capability]) -> Vec<ControlGroup> {
    let mut groups: Vec<(Capability, ControlGroup)> = Vec::new();
    for &cap in caps {
        let CapView::Control {
            kind,
            min,
            max,
            unit,
        } = view(cap)
        else {
            continue;
        };
        if let Some((_, group)) = groups.iter_mut().find(|(other, _)| *other == cap) {
            group.count += 1;
            continue;
        }
        groups.push((
            cap,
            ControlGroup {
                label: capability_label(cap).into(),
                icon: icon(cap),
                kind,
                min,
                max,
                unit: unit.into(),
                count: 1,
            },
        ));
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

// Splits groups into two columns of about equal height, keeping their order within each column.
fn columns(groups: Vec<ControlGroup>) -> (Vec<ControlGroup>, Vec<ControlGroup>) {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let (mut left_rows, mut right_rows) = (0, 0);
    for group in groups {
        // A group's height is its rows plus its header.
        let rows = group.count + 1;
        if left_rows <= right_rows {
            left_rows += rows;
            left.push(group);
        } else {
            right_rows += rows;
            right.push(group);
        }
    }
    (left, right)
}

enum CapView {
    Control {
        kind: ControlKind,
        min: i32,
        max: i32,
        unit: &'static str,
    },
    Reading {
        unit: &'static str,
    },
}

// How the control tab shows a capability. Ranges and units follow the capability spec, except
// setpoint: its spec range is the raw int16, so it uses a typical room range instead.
fn view(capability: Capability) -> CapView {
    let control = |kind, min, max, unit| CapView::Control {
        kind,
        min,
        max,
        unit,
    };
    let reading = |unit| CapView::Reading { unit };
    match capability {
        Capability::Generic => control(ControlKind::Stepper, -32768, 32767, ""),
        Capability::Switch => control(ControlKind::Toggle, 0, 1, ""),
        Capability::Trigger => control(ControlKind::Trigger, 0, 1, ""),
        Capability::Brightness | Capability::Saturation | Capability::Volume => {
            control(ControlKind::Slider, 0, 100, "%")
        }
        Capability::Hue => control(ControlKind::Hue, 0, 360, "°"),
        Capability::ColorTemp => control(ControlKind::ColorTemp, 1000, 10000, " K"),
        Capability::Setpoint => control(ControlKind::Slider, 5, 35, " °C"),
        Capability::Angle => control(ControlKind::Angle, 0, 360, "°"),
        Capability::Speed => control(ControlKind::Slider, -100, 100, "%"),
        Capability::Button | Capability::Motion | Capability::Contact => reading(""),
        Capability::Temperature => reading("°C"),
        Capability::Humidity | Capability::SoilMoisture | Capability::Battery => reading("%"),
        Capability::Pressure => reading("hPa"),
        Capability::Illuminance => reading("lx"),
        Capability::Co2 => reading("ppm"),
        Capability::Pm25 => reading("µg/m³"),
        Capability::Distance => reading("mm"),
        Capability::SoundLevel => reading("dB"),
        Capability::Voltage => reading("V"),
        Capability::Current => reading("A"),
        Capability::Power => reading("W"),
    }
}

// Lucide icon for a capability type.
fn icon(capability: Capability) -> Image {
    let svg: &[u8] = match capability {
        Capability::Generic => include_bytes!("ui/icons/hash.svg"),
        Capability::Switch => include_bytes!("ui/icons/power.svg"),
        Capability::Button => include_bytes!("ui/icons/circle-dot.svg"),
        Capability::Trigger => include_bytes!("ui/icons/play.svg"),
        Capability::Brightness => include_bytes!("ui/icons/sun.svg"),
        Capability::Hue => include_bytes!("ui/icons/palette.svg"),
        Capability::Saturation => include_bytes!("ui/icons/droplet.svg"),
        Capability::ColorTemp => include_bytes!("ui/icons/thermometer-sun.svg"),
        Capability::Temperature => include_bytes!("ui/icons/thermometer.svg"),
        Capability::Humidity => include_bytes!("ui/icons/droplets.svg"),
        Capability::Pressure => include_bytes!("ui/icons/gauge.svg"),
        Capability::Setpoint => include_bytes!("ui/icons/target.svg"),
        Capability::Illuminance => include_bytes!("ui/icons/sun-dim.svg"),
        Capability::SoilMoisture => include_bytes!("ui/icons/sprout.svg"),
        Capability::Co2 => include_bytes!("ui/icons/cloud.svg"),
        Capability::Pm25 => include_bytes!("ui/icons/wind.svg"),
        Capability::Motion => include_bytes!("ui/icons/person-standing.svg"),
        Capability::Contact => include_bytes!("ui/icons/door-open.svg"),
        Capability::Angle => include_bytes!("ui/icons/rotate-cw.svg"),
        Capability::Speed => include_bytes!("ui/icons/circle-gauge.svg"),
        Capability::Distance => include_bytes!("ui/icons/ruler.svg"),
        Capability::Volume => include_bytes!("ui/icons/volume-2.svg"),
        Capability::SoundLevel => include_bytes!("ui/icons/audio-lines.svg"),
        Capability::Battery => include_bytes!("ui/icons/battery-medium.svg"),
        Capability::Voltage => include_bytes!("ui/icons/zap.svg"),
        Capability::Current => include_bytes!("ui/icons/activity.svg"),
        Capability::Power => include_bytes!("ui/icons/plug-zap.svg"),
    };
    // The icons are bundled and known to parse, so a failure only drops the icon.
    Image::load_from_svg_data(svg).unwrap_or_default()
}

fn capability_label(capability: Capability) -> &'static str {
    match capability {
        Capability::Generic => "Generic",
        Capability::Switch => "Switch",
        Capability::Button => "Button",
        Capability::Trigger => "Trigger",
        Capability::Brightness => "Brightness",
        Capability::Hue => "Hue",
        Capability::Saturation => "Saturation",
        Capability::ColorTemp => "Color temperature",
        Capability::Temperature => "Temperature",
        Capability::Humidity => "Humidity",
        Capability::Pressure => "Pressure",
        Capability::Setpoint => "Setpoint",
        Capability::Illuminance => "Illuminance",
        Capability::SoilMoisture => "Soil moisture",
        Capability::Co2 => "CO2",
        Capability::Pm25 => "PM2.5",
        Capability::Motion => "Motion",
        Capability::Contact => "Contact",
        Capability::Angle => "Angle",
        Capability::Speed => "Speed",
        Capability::Distance => "Distance",
        Capability::Volume => "Volume",
        Capability::SoundLevel => "Sound level",
        Capability::Battery => "Battery",
        Capability::Voltage => "Voltage",
        Capability::Current => "Current",
        Capability::Power => "Power",
    }
}
