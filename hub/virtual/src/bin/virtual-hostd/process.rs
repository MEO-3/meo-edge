use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use uuid::Uuid;

const STOP_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_POLL: Duration = Duration::from_millis(20);

/// The `virtual-node` processes, by node id.
#[derive(Default)]
pub struct Processes(HashMap<Uuid, Child>);

impl Processes {
    pub fn is_running(&mut self, id: Uuid) -> bool {
        self.0
            .get_mut(&id)
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    /// Starts the node's process, unless it is running.
    pub fn start(&mut self, id: Uuid) -> hub::Result<()> {
        if self.is_running(id) {
            return Ok(());
        }
        let program = std::env::current_exe()?.with_file_name("virtual-node");
        let child = Command::new(&program)
            .arg(id.to_string())
            // The node stops when this pipe closes, so it also stops if the daemon dies.
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run {}: {e}", program.display()))?;
        self.0.insert(id, child);
        Ok(())
    }

    /// Stops the node's process and waits for it to end. Kills it if it takes too long.
    pub fn stop(&mut self, id: Uuid) -> hub::Result<()> {
        let Some(mut child) = self.0.remove(&id) else {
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
