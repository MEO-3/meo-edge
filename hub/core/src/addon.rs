use futures_util::future::BoxFuture;
use serde::Serialize;
use serde_json::Value;

use crate::Result;

/// An addon: a set of actions the hub can call.
pub trait Addon: Send + Sync {
    fn manifest(&self) -> &Manifest;

    /// Runs `action` with `input`; both sides are JSON, decoded by the addon into its own types.
    fn call<'a>(&'a self, action: &'a str, input: Value) -> BoxFuture<'a, Result<Value>>;
}

/// What an addon is and which actions it offers.
#[derive(Debug, Serialize)]
pub struct Manifest {
    pub id: &'static str,
    pub actions: &'static [Action],
}

#[derive(Debug, Serialize)]
pub struct Action {
    pub name: &'static str,
    pub description: &'static str,
}

impl Manifest {
    #[must_use]
    pub fn has_action(&self, name: &str) -> bool {
        self.actions.iter().any(|action| action.name == name)
    }
}
