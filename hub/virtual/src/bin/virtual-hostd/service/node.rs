use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use rstore::{Filter, Store};
use uuid::Uuid;

use crate::entity::{Node, NodeStatus};

const STOP_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_POLL: Duration = Duration::from_millis(20);

pub struct NodeService {
    store: Store,
    processes: HashMap<Uuid, Child>,
}

impl NodeService {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            processes: HashMap::new(),
        }
    }

    pub fn start_enabled(&mut self) -> hub::Result<()> {
        for node in self.store.read_all::<Node>()? {
            if node.enabled
                && let Err(e) = self.start_process(node.id)
            {
                eprintln!("node {}: {e}", node.id);
            }
        }
        Ok(())
    }

    pub fn list(&self) -> hub::Result<Vec<Node>> {
        Ok(self.store.read_all()?)
    }

    pub fn status(&mut self, node: &Node) -> NodeStatus {
        if !node.enabled {
            NodeStatus::Stopped
        } else if self.is_running(node.id) {
            NodeStatus::Running
        } else {
            NodeStatus::Failed
        }
    }

    pub fn create(&self, name: &str) -> hub::Result<Node> {
        let node = Node {
            id: Uuid::new_v4(),
            name: name.into(),
            enabled: false,
        };
        self.store.upsert(&node)?;
        Ok(node)
    }

    pub fn start(&mut self, mut node: Node) -> hub::Result<()> {
        node.enabled = true;
        self.store.upsert(&node)?;
        self.start_process(node.id)
    }

    pub fn stop(&mut self, mut node: Node) -> hub::Result<()> {
        node.enabled = false;
        self.store.upsert(&node)?;
        self.stop_process(node.id)
    }

    pub fn delete(&self, node: &Node) -> hub::Result<()> {
        if node.enabled {
            return Err("stop the node first".into());
        }
        self.store
            .delete::<Node>(&[Filter::match_text("id", node.id.to_string())])?;
        Ok(())
    }

    fn is_running(&mut self, id: Uuid) -> bool {
        self.processes
            .get_mut(&id)
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    fn start_process(&mut self, id: Uuid) -> hub::Result<()> {
        if self.is_running(id) {
            return Ok(());
        }
        let program = std::env::current_exe()?.with_file_name("virtual-node");
        let child = Command::new(&program)
            .arg(id.to_string())
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run {}: {e}", program.display()))?;
        self.processes.insert(id, child);
        Ok(())
    }

    fn stop_process(&mut self, id: Uuid) -> hub::Result<()> {
        let Some(mut child) = self.processes.remove(&id) else {
            return Ok(());
        };
        drop(child.stdin.take());

        let deadline = Instant::now() + STOP_TIMEOUT;
        while child.try_wait()?.is_none() {
            if Instant::now() > deadline {
                child.kill()?;
                child.wait()?;
                break;
            }
            sleep(STOP_POLL);
        }
        Ok(())
    }
}
