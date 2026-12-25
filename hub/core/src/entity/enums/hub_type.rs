#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubType {
    /// The hardware edge.
    Edge,
    /// The virtual hub.
    Virtual,
}
