use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum PropType {
    // General
    Generic = 0,
    Switch = 1,
    Button = 2,

    // Light
    Brightness = 10,
    Hue = 11,
    Saturation = 12,
    ColorTemp = 13,

    // Climate
    Temperature = 20,
    Humidity = 21,
    Pressure = 22,
    Setpoint = 23,

    // Environment
    Illuminance = 30,
    SoilMoisture = 31,
    Co2 = 32,
    Pm25 = 33,
    Pm10 = 34,

    // Presence
    Motion = 40,
    Contact = 41,
    Occupancy = 42,

    // Position
    Angle = 50,
    Speed = 51,
    Distance = 52,

    // Sound
    Volume = 60,
    SoundLevel = 61,

    // Power
    Battery = 70,
    Voltage = 71,
    Current = 72,
    Power = 73,
    Frequency = 74,

    // Safety
    Smoke = 80,
    Gas = 81,
    WaterLeak = 82,
}
