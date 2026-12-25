use std::fmt::Write;

use uuid::Uuid;

use crate::entity::{Node, NodeStatus};
use crate::service::NodeService;

// Same lengths as git.
const SHORT_ID_LENGTH: usize = 7;
const MIN_ID_LENGTH: usize = 4;

pub fn create(nodes: &NodeService, name: &str) -> hub::Result<String> {
    if name.is_empty() {
        return Err("usage: create <name>".into());
    }
    let node = nodes.create(name)?;
    Ok(format!("{}\n", short(node.id)))
}

pub fn list(nodes: &mut NodeService) -> hub::Result<String> {
    let mut reply = String::new();
    for node in nodes.list()? {
        let status = match nodes.status(&node) {
            NodeStatus::Stopped => "stopped",
            NodeStatus::Running => "running",
            NodeStatus::Failed => "failed",
        };
        // Name last, because names may contain spaces.
        writeln!(reply, "{} {status} {}", short(node.id), node.name)?;
    }
    Ok(reply)
}

pub fn start(nodes: &mut NodeService, id: &str) -> hub::Result<String> {
    let node = find(nodes, id)?;
    nodes.start(node)?;
    Ok("ok\n".into())
}

pub fn stop(nodes: &mut NodeService, id: &str) -> hub::Result<String> {
    let node = find(nodes, id)?;
    nodes.stop(node)?;
    Ok("ok\n".into())
}

pub fn delete(nodes: &NodeService, id: &str) -> hub::Result<String> {
    let node = find(nodes, id)?;
    nodes.delete(&node)?;
    Ok("ok\n".into())
}

fn short(id: Uuid) -> String {
    id.to_string()[..SHORT_ID_LENGTH].into()
}

/// Finds a node by the start of the node id.
fn find(nodes: &NodeService, prefix: &str) -> hub::Result<Node> {
    if prefix.len() < MIN_ID_LENGTH {
        return Err(format!("give at least {MIN_ID_LENGTH} characters of the id").into());
    }
    let mut found = nodes.list()?;
    found.retain(|node| node.id.to_string().starts_with(prefix));
    if found.len() > 1 {
        // Show full ids, because the short ones look the same.
        let ids: Vec<_> = found.iter().map(|node| node.id.to_string()).collect();
        return Err(format!("ambiguous id: {}", ids.join(", ")).into());
    }
    found.pop().ok_or_else(|| "no such node".into())
}
