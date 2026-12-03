# MEO Open Specification: Device attributes

## Device attribute.

| Attribute       | Required | Meaning                                                                                                              |
|-----------------|----------|----------------------------------------------------------------------------------------------------------------------|
| `devId`         | yes      | Stable unique identity, assigned at provisioning; never renamed or reused                                            |
| `name`          | no       | Human label given by the user; free text, may change                                                                 |
| `desc`          | no       | Free-text note about the device                                                                                      |
| `macAddr`       | yes      | Hardware MAC address reported by the device                                                                          |
| `transportType` | yes      | How the device reaches the edge; see [Transport type](#transport-type)                                               |
| `model`         | yes      | Product model set by the firmware                                                                                    |
| `fwVersion`     | yes      | Firmware version reported by the device; `0.0.0` if unset                                                            |
| `caps`          | yes      | Ordered list of the device's capability types; see [Capability](specs__dev_capability.md)                             |

### Transport type

| Value | Transport |
|-------|-----------|
| `0`   | Generic   |
| `1`   | Wi-Fi LAN |
| `2`   | BLE       |
| `3`   | Zigbee    |
| `4`   | LoRa      |
| `5`   | Matter    |
| `20`  | RS485     |
| `21`  | RS232     |
