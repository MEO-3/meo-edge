use uuid::Uuid;

use super::HubType;

/// A hub's identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HubInfo {
    pub id: Uuid,
    pub hub_type: HubType,
}
