use hub::entity::DeviceProp;

use crate::mapping::{Mapping, TUYA_BUTTON};
use crate::protocol::{EnumAttribute, Frame};
use crate::vendor::tuya;

/// A product that the hub supports.
pub struct Product {
    manufacturer: &'static str,
    model: &'static str,
    props: &'static [ProductProp],
    /// Written each time the device joins, since a reset clears them.
    pub settings: &'static [EnumAttribute],
}

struct ProductProp {
    endpoint: u8,
    mapping: Mapping,
}

const PRODUCTS: &[Product] = &[
    // MOES 4-button scene switch
    Product {
        manufacturer: "_TZ3000_xabckq1v",
        model: "TS004F",
        props: &[
            on_endpoint(1, TUYA_BUTTON),
            on_endpoint(2, TUYA_BUTTON),
            on_endpoint(3, TUYA_BUTTON),
            on_endpoint(4, TUYA_BUTTON),
        ],
        settings: &[tuya::EVENT_MODE],
    },
];

const fn on_endpoint(endpoint: u8, mapping: Mapping) -> ProductProp {
    ProductProp { endpoint, mapping }
}

// The model alone is ambiguous: Tuya also sells a knob as TS004F.
pub fn find(manufacturer: &str, model: &str) -> Option<&'static Product> {
    PRODUCTS
        .iter()
        .find(|product| product.manufacturer == manufacturer && product.model == model)
}

impl Product {
    pub fn device_props(&self) -> Vec<DeviceProp> {
        self.props.iter().map(|prop| prop.mapping.prop).collect()
    }

    /// The position and new value of each prop that `frame` has a value for.
    pub fn decode(&self, endpoint: u8, cluster: u16, frame: &Frame<'_>) -> Vec<(u8, i16)> {
        (0..)
            .zip(self.props)
            .filter(|(_, prop)| prop.endpoint == endpoint && prop.mapping.cluster == cluster)
            .filter_map(|(position, prop)| Some((position, (prop.mapping.decode)(frame)?)))
            .collect()
    }
}
