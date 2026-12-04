use std::sync::Arc;

use meo_edge::define::{ActType, PropType};
use meo_edge::entity::{Device, Prop};
use meo_edge::service::{Result, Services};
use slint::{ComponentHandle, Image, ModelRc, VecModel, Weak};
use tokio::runtime::Handle;
use uuid::Uuid;

use crate::{AppWindow, ControlGroup, ControlKind, DeviceItem, Devices, ListItem};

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
    let (props, acts) = (&device.info.props, &device.info.acts);
    let prop_labels = numbered(
        &props
            .iter()
            .map(|prop| prop_label(prop.kind()))
            .collect::<Vec<_>>(),
    );
    let act_labels = numbered(&acts.iter().map(|&act| act_label(act)).collect::<Vec<_>>());
    // A property that can't be written is read out, even if its type could be a control.
    let readings: Vec<ListItem> = props
        .iter()
        .zip(&prop_labels)
        .filter_map(|(prop, label)| {
            let unit = match view(prop.kind()) {
                PropView::Control { .. } if prop.writable() => return None,
                PropView::Control { unit, .. } | PropView::Reading { unit } => unit.trim_start(),
            };
            Some(ListItem {
                label: label.into(),
                icon: prop_icon(prop.kind()),
                unit: unit.into(),
            })
        })
        .collect();
    let (left, right) = columns(controls(props, acts));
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
        summary: summary(props.len(), acts.len()).into(),
        props: model(
            props
                .iter()
                .zip(prop_labels)
                .map(|(prop, label)| ListItem {
                    label: label.into(),
                    icon: prop_icon(prop.kind()),
                    unit: "".into(),
                })
                .collect(),
        ),
        acts: model(
            acts.iter()
                .zip(act_labels)
                .map(|(&act, label)| ListItem {
                    label: label.into(),
                    icon: act_icon(act),
                    unit: "".into(),
                })
                .collect(),
        ),
        readings: model(readings),
        left_controls: model(left),
        right_controls: model(right),
    }
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

// "3 properties, 1 action"; a part with no entries is left out.
fn summary(props: usize, acts: usize) -> String {
    let count = |n: usize, one: &str, many: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    match (props, acts) {
        (_, 0) => count(props, "property", "properties"),
        (0, _) => count(acts, "action", "actions"),
        _ => format!(
            "{}, {}",
            count(props, "property", "properties"),
            count(acts, "action", "actions")
        ),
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

// Repeated labels are numbered in declaration order: Speed 1, Speed 2, ...
fn numbered(labels: &[&str]) -> Vec<String> {
    labels
        .iter()
        .enumerate()
        .map(|(idx, &label)| {
            if labels.iter().filter(|&&other| other == label).count() > 1 {
                let nth = labels[..=idx]
                    .iter()
                    .filter(|&&other| other == label)
                    .count();
                format!("{label} {nth}")
            } else {
                label.to_string()
            }
        })
        .collect()
}

// One group per writable property type, then one per action type, in order of first appearance.
fn controls(props: &[Prop], acts: &[ActType]) -> Vec<ControlGroup> {
    let mut groups: Vec<ControlGroup> = Vec::new();
    let mut add = |label: &str, icon: Image, kind, min, max, unit: &str| {
        if let Some(group) = groups.iter_mut().find(|group| group.label == label) {
            group.count += 1;
            return;
        }
        groups.push(ControlGroup {
            label: label.into(),
            icon,
            kind,
            min,
            max,
            unit: unit.into(),
            count: 1,
        });
    };
    for prop in props.iter().filter(|prop| prop.writable()) {
        if let PropView::Control {
            kind,
            min,
            max,
            unit,
        } = view(prop.kind())
        {
            add(
                prop_label(prop.kind()),
                prop_icon(prop.kind()),
                kind,
                min,
                max,
                unit,
            );
        }
    }
    for &act in acts {
        add(act_label(act), act_icon(act), ControlKind::Action, 0, 0, "");
    }
    groups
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

enum PropView {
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

// How the control tab shows a property type. Ranges and units follow the property spec, except
// setpoint: its spec range is the raw int16, so it uses a typical room range instead.
fn view(kind: PropType) -> PropView {
    let control = |kind, min, max, unit| PropView::Control {
        kind,
        min,
        max,
        unit,
    };
    let reading = |unit| PropView::Reading { unit };
    match kind {
        PropType::Generic => control(ControlKind::Stepper, -32768, 32767, ""),
        PropType::Switch => control(ControlKind::Toggle, 0, 1, ""),
        PropType::Brightness | PropType::Saturation | PropType::Volume => {
            control(ControlKind::Slider, 0, 100, "%")
        }
        PropType::Hue => control(ControlKind::Hue, 0, 360, "°"),
        PropType::ColorTemp => control(ControlKind::ColorTemp, 1000, 10000, " K"),
        PropType::Setpoint => control(ControlKind::Slider, 5, 35, " °C"),
        PropType::Angle => control(ControlKind::Angle, 0, 360, "°"),
        PropType::Speed => control(ControlKind::Slider, -100, 100, "%"),
        PropType::Button | PropType::Motion | PropType::Contact => reading(""),
        PropType::Temperature => reading("°C"),
        PropType::Humidity | PropType::SoilMoisture | PropType::Battery => reading("%"),
        PropType::Pressure => reading("hPa"),
        PropType::Illuminance => reading("lx"),
        PropType::Co2 => reading("ppm"),
        PropType::Pm25 => reading("µg/m³"),
        PropType::Distance => reading("mm"),
        PropType::SoundLevel => reading("dB"),
        PropType::Voltage => reading("V"),
        PropType::Current => reading("A"),
        PropType::Power => reading("W"),
    }
}

// Lucide icon for a property type.
fn prop_icon(kind: PropType) -> Image {
    let svg: &[u8] = match kind {
        PropType::Generic => include_bytes!("ui/icons/hash.svg"),
        PropType::Switch => include_bytes!("ui/icons/power.svg"),
        PropType::Button => include_bytes!("ui/icons/circle-dot.svg"),
        PropType::Brightness => include_bytes!("ui/icons/sun.svg"),
        PropType::Hue => include_bytes!("ui/icons/palette.svg"),
        PropType::Saturation => include_bytes!("ui/icons/droplet.svg"),
        PropType::ColorTemp => include_bytes!("ui/icons/thermometer-sun.svg"),
        PropType::Temperature => include_bytes!("ui/icons/thermometer.svg"),
        PropType::Humidity => include_bytes!("ui/icons/droplets.svg"),
        PropType::Pressure => include_bytes!("ui/icons/gauge.svg"),
        PropType::Setpoint => include_bytes!("ui/icons/target.svg"),
        PropType::Illuminance => include_bytes!("ui/icons/sun-dim.svg"),
        PropType::SoilMoisture => include_bytes!("ui/icons/sprout.svg"),
        PropType::Co2 => include_bytes!("ui/icons/cloud.svg"),
        PropType::Pm25 => include_bytes!("ui/icons/wind.svg"),
        PropType::Motion => include_bytes!("ui/icons/person-standing.svg"),
        PropType::Contact => include_bytes!("ui/icons/door-open.svg"),
        PropType::Angle => include_bytes!("ui/icons/rotate-cw.svg"),
        PropType::Speed => include_bytes!("ui/icons/circle-gauge.svg"),
        PropType::Distance => include_bytes!("ui/icons/ruler.svg"),
        PropType::Volume => include_bytes!("ui/icons/volume-2.svg"),
        PropType::SoundLevel => include_bytes!("ui/icons/audio-lines.svg"),
        PropType::Battery => include_bytes!("ui/icons/battery-medium.svg"),
        PropType::Voltage => include_bytes!("ui/icons/zap.svg"),
        PropType::Current => include_bytes!("ui/icons/activity.svg"),
        PropType::Power => include_bytes!("ui/icons/plug-zap.svg"),
    };
    svg_image(svg)
}

// Lucide icon for an action type.
fn act_icon(kind: ActType) -> Image {
    let svg: &[u8] = match kind {
        ActType::Identify => include_bytes!("ui/icons/play.svg"),
    };
    svg_image(svg)
}

// The icons are bundled and known to parse, so a failure only drops the icon.
fn svg_image(svg: &[u8]) -> Image {
    Image::load_from_svg_data(svg).unwrap_or_default()
}

fn prop_label(kind: PropType) -> &'static str {
    match kind {
        PropType::Generic => "Generic",
        PropType::Switch => "Switch",
        PropType::Button => "Button",
        PropType::Brightness => "Brightness",
        PropType::Hue => "Hue",
        PropType::Saturation => "Saturation",
        PropType::ColorTemp => "Color temperature",
        PropType::Temperature => "Temperature",
        PropType::Humidity => "Humidity",
        PropType::Pressure => "Pressure",
        PropType::Setpoint => "Setpoint",
        PropType::Illuminance => "Illuminance",
        PropType::SoilMoisture => "Soil moisture",
        PropType::Co2 => "CO2",
        PropType::Pm25 => "PM2.5",
        PropType::Motion => "Motion",
        PropType::Contact => "Contact",
        PropType::Angle => "Angle",
        PropType::Speed => "Speed",
        PropType::Distance => "Distance",
        PropType::Volume => "Volume",
        PropType::SoundLevel => "Sound level",
        PropType::Battery => "Battery",
        PropType::Voltage => "Voltage",
        PropType::Current => "Current",
        PropType::Power => "Power",
    }
}

fn act_label(kind: ActType) -> &'static str {
    match kind {
        ActType::Identify => "Identify",
    }
}
