# MEO Open Specification: Edge to device MQTT

`{deviceId}` is the device's Wi-Fi MAC, lowercase hex without separators. Payloads are JSON.

## Edge to device topic.

### `meo/v1/device/{deviceId}/req`

- Direction: edge → device
- Retained: no

Read the value of a cap:

```json
{"seq": 3, "op": "read", "cap": 0}
```

Write a value to a cap:

```json
{"seq": 4, "op": "write", "cap": 0, "value": 1}
```

- `seq`: non-negative integer chosen by the edge; the device echoes it in the reply.
- `cap`: index of the cap in the device's `caps`.
- `value`: signed 16-bit integer.

A message without a valid `seq` is dropped without a reply.

### `meo/v1/device/{deviceId}/res`

- Direction: device → edge
- Retained: no

Reply to a read or write; `value` is the cap's current value:

```json
{"seq": 4, "ok": true, "value": 1}
```

Error reply; see [Error code](#error-code):

```json
{"seq": 4, "ok": false, "error": 2}
```

### `meo/v1/device/{deviceId}/event`

- Direction: device → edge
- Retained: no

Value the device sends on its own:

```json
{"cap": 1, "value": 2345}
```

## Error code

| Value | Error              | Meaning                                       |
|-------|--------------------|-----------------------------------------------|
| `1`   | `bad_request`      | Missing or invalid `op`, `cap` or `value`     |
| `2`   | `unknown_cap`      | `cap` is not an index in the device's `caps`  |
| `3`   | `handle_failed`    | The device's write handler failed             |
| `4`   | `op_not_supported` | The cap has no handler for this operation     |
