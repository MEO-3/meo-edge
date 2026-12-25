use std::fmt::Write;

use rstore::{Filter, Store};
use uuid::Uuid;

use crate::daemon::State;
use crate::entity::Node;

// The same lengths as git.
const SHORT_ID_LENGTH: usize = 7;
const MIN_ID_LENGTH: usize = 4;

/// Runs a command line on the daemon and returns its reply. Blocks until it is done.
pub fn handle(state: &mut State, line: &str) -> String {
    let (command, argument) = line.split_once(' ').unwrap_or((line, ""));
    let result = match command {
        "health" => Ok("ok\n".into()),
        "create" => create(&state.store, argument.trim()),
        "list" => list(state),
        "start" => start(state, argument.trim()),
        "stop" => stop(state, argument.trim()),
        "delete" => delete(&state.store, argument.trim()),
        _ => Err("unknown command".into()),
    };
    result.unwrap_or_else(|e| format!("error: {e}\n"))
}

fn create(store: &Store, name: &str) -> hub::Result<String> {
    if name.is_empty() {
        return Err("usage: create <name>".into());
    }
    let node = Node {
        id: Uuid::new_v4(),
        name: name.into(),
        enabled: false,
    };
    store.upsert(&node)?;
    Ok(format!("{}\n", short(node.id)))
}

fn list(state: &mut State) -> hub::Result<String> {
    let mut reply = String::new();
    for node in state.store.read_all::<Node>()? {
        let status = if !node.enabled {
            "stopped"
        } else if state.processes.is_running(node.id) {
            "running"
        } else {
            "failed"
        };
        // The name goes last because it may contain spaces.
        writeln!(reply, "{} {status} {}", short(node.id), node.name)?;
    }
    Ok(reply)
}

fn start(state: &mut State, id: &str) -> hub::Result<String> {
    let mut node = find(&state.store, id)?;
    node.enabled = true;
    state.store.upsert(&node)?;
    state.processes.start(node.id)?;
    Ok("ok\n".into())
}

fn stop(state: &mut State, id: &str) -> hub::Result<String> {
    let mut node = find(&state.store, id)?;
    node.enabled = false;
    state.store.upsert(&node)?;
    state.processes.stop(node.id)?;
    Ok("ok\n".into())
}

fn delete(store: &Store, id: &str) -> hub::Result<String> {
    let node = find(store, id)?;
    if node.enabled {
        return Err("stop the node first".into());
    }
    store.delete::<Node>(&[Filter::match_text("id", node.id.to_string())])?;
    Ok("ok\n".into())
}

/// The start of an id, as shown to the user.
fn short(id: Uuid) -> String {
    id.to_string()[..SHORT_ID_LENGTH].into()
}

/// The only node whose id starts with `prefix`.
fn find(store: &Store, prefix: &str) -> hub::Result<Node> {
    if prefix.len() < MIN_ID_LENGTH {
        return Err(format!("give at least {MIN_ID_LENGTH} characters of the id").into());
    }
    let mut nodes = store.read_all::<Node>()?;
    nodes.retain(|node| node.id.to_string().starts_with(prefix));
    if nodes.len() > 1 {
        // In full, so the user can tell them apart.
        let ids: Vec<_> = nodes.iter().map(|node| node.id.to_string()).collect();
        return Err(format!("ambiguous id: {}", ids.join(", ")).into());
    }
    nodes.pop().ok_or_else(|| "no such node".into())
}
