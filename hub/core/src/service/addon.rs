use std::collections::HashMap;
use std::sync::Arc;

use crate::Result;
use crate::addon::{Addon, Manifest};

/// The addons registered with the hub, by id.
#[derive(Clone, Default)]
pub struct AddonService {
    addons: HashMap<&'static str, Arc<dyn Addon>>,
}

impl AddonService {
    /// # Errors
    ///
    /// Returns an error if an addon with the same id is already registered.
    pub fn register(&mut self, addon: Arc<dyn Addon>) -> Result<()> {
        let id = addon.manifest().id;
        if self.addons.contains_key(id) {
            return Err(format!("addon {id} is already registered").into());
        }
        self.addons.insert(id, addon);
        Ok(())
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<Arc<dyn Addon>> {
        self.addons.get(id).cloned()
    }

    #[must_use]
    pub fn manifests(&self) -> Vec<&Manifest> {
        let mut manifests: Vec<_> = self.addons.values().map(|addon| addon.manifest()).collect();
        manifests.sort_by_key(|manifest| manifest.id);
        manifests
    }
}
