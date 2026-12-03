# MEO Open Specification: Edge to cloud MQTT

## Edge to cloud topic.

### `meo/v1/edge/{edgeId}/status`

- Direction: edge → cloud
- Retained: yes

Payload: `online` / `offline`; `offline` is the last will.

### `meo/v1/edge/{edgeId}/event/{devId}`

- Direction: edge → cloud
- Retained: no

```json
{"cap": 1, "value": 2345}
```

### `meo/v1/edge/{edgeId}/req`

- Direction: cloud → edge
- Retained: no

```json
{"requestId": "...", "op": 12, "args": {}}
```

### `meo/v1/edge/{edgeId}/res`

- Direction: edge → cloud
- Retained: no

```json
{"requestId": "...", "ok": true, "data": {}}
```

```json
{"requestId": "...", "ok": false, "error": {"code": 0, "message": "..."}}
```

### `meo/v1/edge/{edgeId}/dev/{devId}/cap/{capIdx}`

Not defined yet.
