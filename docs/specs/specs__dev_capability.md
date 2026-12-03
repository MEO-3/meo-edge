# MEO Open Specification: Device capability

Each entry in `caps` is a [capability type](#capability-type) number, e.g. `"caps": [1, 5]`. A capability is identified by its index in `caps`. Its value is a unsigned 16-bit integer.

## Capability type

Real value = `value` × scale. Range is the limit on the raw `value`.

| Value | Type          | Range              | Unit  | Scale | Access     |
|-------|---------------|--------------------|-------|-------|------------|
| `0`   | `generic`     | `(-32768-32767)`   | none  | 1     | read/write |
| `1`   | `switch`      | `(0-1)`            | none  | 1     | read/write |
| `2`   | `brightness`  | `(0-100)`          | `%`   | 1     | read/write |
| `3`   | `hue`         | `(0-360)`          | `deg` | 1     | read/write |
| `4`   | `saturation`  | `(0-100)`          | `%`   | 1     | read/write |
| `5`   | `temperature` | `(-32768-32767)`   | `Cel` | 0.01  | read       |
| `6`   | `humidity`    | `(0-10000)`        | `%RH` | 0.01  | read       |
