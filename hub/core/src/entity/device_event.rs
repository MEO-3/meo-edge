#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEvent {
    /// A device was added, changed or removed.
    Changed,
    /// `value` is the new value of `prop` or, for a button, the kind of press.
    Notify { elm_id: u16, prop: u8, value: i16 },
}
