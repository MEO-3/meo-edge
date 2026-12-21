use futures_util::future::BoxFuture;

use crate::Result;
use crate::addon::Addon;

/// An addon that also brings devices in, through a worker of its own.
pub trait Integration: Addon {
    /// The integration's worker; the hub spawns it as a task.
    fn run(&self) -> BoxFuture<'_, Result<()>>;
}
