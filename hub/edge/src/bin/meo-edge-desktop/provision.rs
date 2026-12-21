use std::cmp::Reverse;
use std::sync::Arc;
use std::time::Duration;

use hub_edge::service::Services;
use hub_integration_meo::WifiCredentials;
use hub_integration_meo::define::{ProvisionMethod, ProvisionStatus};
use slint::{ComponentHandle, ModelRc, VecModel};
use tokio::runtime::Handle;

use crate::{AppWindow, Devices, FoundDevice, Provision};

const PROGRESS_POLL: Duration = Duration::from_millis(300);

/// Wires the provision page to the provision service.
pub fn bind(ui: &AppWindow, runtime: &Handle, services: &Arc<Services>) {
    bind_scan(ui, runtime, services);
    bind_provision(ui, runtime, services);
}

fn bind_scan(ui: &AppWindow, runtime: &Handle, services: &Arc<Services>) {
    ui.global::<Provision>().on_scan({
        let (ui, runtime, services) = (ui.as_weak(), runtime.clone(), services.clone());
        move || {
            if let Some(ui) = ui.upgrade() {
                let provision = ui.global::<Provision>();
                provision.set_scanning(true);
                provision.set_found(ModelRc::default());
                provision.set_error("".into());
            }
            let (ui, services) = (ui.clone(), services.clone());
            runtime.spawn(async move {
                let result = services
                    .provision
                    .scan()
                    .await
                    .map_err(|error| error.to_string());
                let _ = ui.upgrade_in_event_loop(move |ui| {
                    let provision = ui.global::<Provision>();
                    provision.set_scanning(false);
                    match result {
                        Ok(mut found) => {
                            found.sort_by_key(|device| Reverse(device.rssi));
                            let items: Vec<FoundDevice> = found
                                .iter()
                                .map(|device| FoundDevice {
                                    name: device.name.as_deref().unwrap_or("Unnamed device").into(),
                                    address: device.address.as_str().into(),
                                })
                                .collect();
                            provision.set_found(ModelRc::new(VecModel::from(items)));
                        }
                        Err(error) => provision.set_error(error.into()),
                    }
                });
            });
        }
    });
}

fn bind_provision(ui: &AppWindow, runtime: &Handle, services: &Arc<Services>) {
    ui.global::<Provision>().on_provision({
        let (ui, runtime, services) = (ui.as_weak(), runtime.clone(), services.clone());
        move |address, ssid, password| {
            if let Some(ui) = ui.upgrade() {
                let provision = ui.global::<Provision>();
                provision.set_running(true);
                provision.set_step(0);
                provision.set_error("".into());
            }
            let (ui, services) = (ui.clone(), services.clone());
            let address = address.to_string();
            let credentials = WifiCredentials {
                ssid: ssid.into(),
                password: password.into(),
            };
            runtime.spawn(async move {
                let provisioning =
                    services
                        .provision
                        .provision(ProvisionMethod::Ble, &address, &credentials);
                tokio::pin!(provisioning);

                // The service reports progress only through its session, so poll it while the
                // session runs.
                let mut poll = tokio::time::interval(PROGRESS_POLL);
                let result = loop {
                    tokio::select! {
                        result = &mut provisioning => break result,
                        _ = poll.tick() => {
                            let step = services
                                .provision
                                .session(&address)
                                .and_then(|session| progress_step(session.status));
                            if let Some(step) = step {
                                let _ = ui.upgrade_in_event_loop(move |ui| {
                                    ui.global::<Provision>().set_step(step);
                                });
                            }
                        }
                    }
                };

                let result = result.map(|_| ()).map_err(|error| error.to_string());
                let _ = ui.upgrade_in_event_loop(move |ui| {
                    let provision = ui.global::<Provision>();
                    provision.set_running(false);
                    match result {
                        Ok(()) => {
                            provision.set_step(3);
                            ui.global::<Devices>().invoke_refresh();
                        }
                        Err(error) => provision.set_error(error.into()),
                    }
                });
            });
        }
    });
}

// Index into the setup steps of the provision dialog; a failed session keeps the step it failed at.
fn progress_step(status: ProvisionStatus) -> Option<i32> {
    match status {
        ProvisionStatus::Created | ProvisionStatus::Connecting => Some(0),
        ProvisionStatus::ReadingInfo => Some(1),
        ProvisionStatus::JoiningNetwork => Some(2),
        ProvisionStatus::Provisioned => Some(3),
        ProvisionStatus::Failed => None,
    }
}
