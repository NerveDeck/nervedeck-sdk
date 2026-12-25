# NerveDeck plugin protocol reference (v2)

<!-- Generated from the nervedeck-protocol crate (nervedeck-sdk repo). Do not edit: change the Rust types and run `NERVEDECK_BLESS=1 cargo test -p nervedeck-protocol --features schema`. -->

A plugin is a process NerveDeck starts. The two talk over the plugin's stdin and stdout, one JSON object per line (UTF-8, `\n`-terminated). Logs go to stderr; stdout carries frames only. Every frame has a `type`. Unknown types and unknown fields must be ignored, so new optional fields and new frame types can appear without a new protocol number; what may change is in `COMPAT.md`.

A session: the host sends `hello`; the plugin answers `ready`; the host sends `sync` with the placed instances, then `invoke`, `request` and `event` frames as the user works; `shutdown` ends it. A plugin built for protocol `p` runs on hosts that support `2..=2` today.

Machine-readable forms: `schema/*.json` (JSON Schema for each direction of both layers, and `payloads.json`).

## Names

- **Features (`hello.features`):** `state_match`, `events`, `notify`, `app_state`, `open_overlay`, `companion_hub`, `signals`, `device`
- **Events (`ready.subscribe`, `subscribe`, `event.event`):** `focus_changed`, `overlay_opened`, `overlay_closed`, `profiles_changed`, `companion_connected`, `companion_disconnected`, `companion_event`
- **Triggers (`invoke.trigger`):** `press`, `hold_start`, `hold_end`, `adjust`, `left`, `right`
- **Request methods (`request.method`):** `query`, `wheel`
- **Host calls (`host_call.method`):** `send_keys`, `notify`, `app_state`, `open_overlay`, `companion_request`, `companion_links`, `device_attach`, `device_detach`, `device_command`

## Host → plugin

### `hello`

Always the first line.

The body of `hello`: who the plugin is and what the host can do.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `protocol` | `number` | yes | The newest protocol number the host speaks. |
| `plugin_id` | `string` | yes | The plugin's id. Action ids are made from it (`make_full_id` in the SDK). |
| `data_dir` | `string` | yes | A folder the plugin owns for its settings and caches. |
| `host_version` | `string` | yes | NerveDeck's version, for logs and bug reports. Check `features`, not this, before using optional behaviour. |
| `features` | `string[]` | no | The `features` this host has. |
| `host_pid` | `number` | no | The host's process id, so a plugin can leave NerveDeck's own windows out of "the target window". |

```json
{"type":"hello","protocol":2,"plugin_id":"example-rust","data_dir":"/tmp/nervedeck/plugin-data/example-rust","host_version":"1.0.0","features":["state_match","events","notify","app_state","open_overlay","companion_hub","signals","device"],"host_pid":4242}
```

### `sync`

The plugin's placed instances, sent after `ready` and whenever they change.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `instances` | `Instance[]` | yes | Every placed instance of this plugin's actions; replaces the previous list. |

```json
{"type":"sync","instances":[{"instance_id":"i1","action_id":"example-rust-mute-0a1b2c3d","inputs":{}}]}
```

### `invoke`

Run one instance. The plugin answers `ack` at once and `done` when the handler returns.

The body of `invoke`: run one placed instance.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | Echoed by `ack` and `done`. |
| `instance_id` | `string` | yes | For a dynamic-wheel child: `"<wheel instance>::<child_id>"`. |
| `action_id` | `string` | yes | The full action id. |
| `trigger` | `string` | yes | A `triggers` value. |
| `inputs` | `unknown` | no | The instance's inputs; for `adjust`, plus `value` (absolute) and/or `delta`. |
| `child_id` | `string` | no | Set when a dynamic wheel's child button was pressed. |

```json
{"type":"invoke","id":"r1","instance_id":"i1","action_id":"example-rust-mute-0a1b2c3d","trigger":"press","inputs":{}}
{"type":"invoke","id":"r2","instance_id":"v1","action_id":"example-rust-volume-4e5f6a7b","trigger":"adjust","inputs":{"value":40}}
{"type":"invoke","id":"r3","instance_id":"w1::3","action_id":"example-rust-recent-8c9d0e1f","trigger":"press","inputs":{},"child_id":"3"}
```

### `request`

Ask the plugin for data; answered by a `result` with the same `id`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | Echoed by the answering `result`. |
| `method` | `string` | yes | A `requests` value. |
| `params` | `unknown` | no | Method-specific arguments. |

```json
{"type":"request","id":"q1","method":"query","params":{"query_id":"items","inputs":{"group":"fruit"}}}
```

### `event`

A host event the plugin subscribed to.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `event` | `string` | yes | An `events` value. |
| `payload` | `unknown` | no | Event-specific data. |

```json
{"type":"event","event":"focus_changed","payload":{"app":"code.exe"}}
{"type":"event","event":"overlay_opened","payload":{"profile_id":"default"}}
{"type":"event","event":"overlay_closed","payload":{}}
{"type":"event","event":"companion_connected","payload":{"link":"photoshop-1","instance":"6f1c2b9e-ps-2026","app":"photoshop","app_version":"27.1.0","name":"Photoshop 2026","version":"1.0.0","features":["layers"]}}
{"type":"event","event":"companion_event","payload":{"link":"photoshop-1","event":"tool_changed","payload":{"tool":"eraser"}}}
{"type":"event","event":"companion_disconnected","payload":{"link":"photoshop-1"}}
```

### `result`

The answer to a plugin's `host_call`.

`result`: the answer to a `request` (plugin → host) or a `host_call` (host → plugin).

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The `id` of the `request` or `host_call` this answers. |
| `ok` | `boolean` | yes | Whether it worked: then `value` is set, else `error`. |
| `value` | `unknown` | no | Present when `ok`. May be `null`, which is kept apart from "absent". |
| `error` | `string` | no | Present when not `ok`. Human-readable; not part of the contract. |

```json
{"type":"result","id":"h1","ok":true,"value":null}
{"type":"result","id":"h2","ok":false,"error":"not possible"}
{"type":"result","id":"c2","ok":true,"value":{"os":"linux","host_version":"1.0.0","overlay_open":false}}
{"type":"result","id":"c5","ok":true,"value":{"id":"7","ok":true,"result":{"tool":"brush"}}}
```

### `signal_demand`

The signals (of those this plugin declares) that some profile rule uses now; replaces the
previous list. A plugin watches only these, and reports each one's current value as it
starts watching. Needs `signals`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `signals` | `string[]` | yes | Signal ids from the plugin's manifest `signals`. |

```json
{"type":"signal_demand","signals":["files.extension"]}
```

### `device_event`

Something for one of the plugin's devices: its deck view or the tiles that changed, with
the images they name. Needs `device`.

The body of the `device_event` frame.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `device_id` | `string` | yes |  |
| `event` | `string` | yes | `deck-view`, `deck-tiles` or `theme`: the events a phone gets. An on-demand device also gets those of `on_demand`. |
| `payload` | `unknown` | no | The event's payload, as a phone gets it. |
| `assets` | `DeviceAsset[]` | no | The images the payload names that this device does not have yet. |

```json
{"type":"device_event","device_id":"AB12CD34","event":"deck-tiles","payload":{"rev":2,"base":1,"tiles":[]},"assets":[{"id":"i1","mime":"image/png","data":"iVBORw0KGgo="}]}
```

### `shutdown`

Stop now. The host kills the process if it is still alive two seconds later.

No fields besides `type`.

```json
{"type":"shutdown"}
```

## Plugin → host

### `ready`

The first line, after `hello`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `protocol` | `number` | yes | The protocol the plugin was built for. |
| `subscribe` | `string[]` | no | `events` to receive from the start. |
| `done` | `boolean` | no | The plugin sends `done` after each invoke's handler returns. Workflows wait for it. |

```json
{"type":"ready","protocol":2,"subscribe":["focus_changed"],"done":true}
```

### `ack`

An `invoke` arrived (liveness).

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The invoke's `id`. |

```json
{"type":"ack","id":"r1"}
```

### `done`

An `invoke`'s handler returned, so its effects have landed.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The invoke's `id`. |

```json
{"type":"done","id":"r1"}
```

### `state`

State and/or a temporary label/icon for one instance, or for every instance of an action.

The body of a `state` frame: a new state and/or a temporary label or icon, and who gets it.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `instance_id` | `string` | no | One instance. Wins over `action_id`. |
| `action_id` | `string` | no | Every instance of this action. |
| `match` | `Record<string, unknown>` | no | With `action_id`: only instances whose inputs hold these values (compared as strings; a missing input counts as `""`). Needs the `state_match` feature. |
| `state` | `string` | no | The new state. A frame without it leaves state and error alone. |
| `label` | `string` | no | The tile's whole title, shown instead of the configured one. The host shows it as sent. |
| `icon` | `string \| null` | no | A live icon shown instead of the configured one, in three cases: a value replaces what the host shows, `null` drops the live icon so the user's pick (or the action's default) shows again, and leaving the field out keeps whatever is showing. |

```json
{"type":"state","instance_id":"i1","state":"muted"}
{"type":"state","action_id":"example-rust-mute-0a1b2c3d","state":"muted","label":"Muted","icon":"mic-off"}
{"type":"state","instance_id":"i1","icon":null}
{"type":"state","action_id":"example-rust-device-volume-2b3c4d5e","match":{"device":"a"},"state":"40"}
{"type":"state","instance_id":"i1","label":"42%"}
```

### `error`

A failure for `instance_id`, else the invoke `id`'s instance, else every instance of
`action_id`.

The body of an `error` frame: what failed, and who gets it.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `instance_id` | `string` | no | One instance. Wins over `action_id`. |
| `action_id` | `string` | no | Every instance of this action. |
| `match` | `Record<string, unknown>` | no | With `action_id`: only instances whose inputs hold these values (compared as strings; a missing input counts as `""`). Needs the `state_match` feature. |
| `id` | `string` | no | The invoke this error ends, when there is one. |
| `message` | `string` | yes | Shown to the user on the action. |

```json
{"type":"error","instance_id":"i1","message":"demo error"}
{"type":"error","action_id":"example-rust-mute-0a1b2c3d","match":{"device":"a"},"id":"r1","message":"demo error"}
```

### `result`

The answer to a host `request`.

`result`: the answer to a `request` (plugin → host) or a `host_call` (host → plugin).

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The `id` of the `request` or `host_call` this answers. |
| `ok` | `boolean` | yes | Whether it worked: then `value` is set, else `error`. |
| `value` | `unknown` | no | Present when `ok`. May be `null`, which is kept apart from "absent". |
| `error` | `string` | no | Present when not `ok`. Human-readable; not part of the contract. |

```json
{"type":"result","id":"q1","ok":true,"value":["apple","pear"]}
{"type":"result","id":"q2","ok":false,"error":"unknown query \"nope\""}
{"type":"result","id":"s1","ok":true,"value":["pdf","png"]}
```

### `host_call`

Ask the host to do something; answered by a `result` with the same `id`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | Echoed by the host's `result`. |
| `method` | `string` | yes | A `host_calls` value. |
| `params` | `unknown` | no | Method-specific arguments. |

```json
{"type":"host_call","id":"c1","method":"send_keys","params":{"keys":"ctrl+m"}}
{"type":"host_call","id":"c2","method":"notify","params":{"message":"Copied","level":"info"}}
{"type":"host_call","id":"c3","method":"app_state","params":{}}
{"type":"host_call","id":"c4","method":"open_overlay","params":{"profile_id":"streaming"}}
{"type":"host_call","id":"c5","method":"companion_request","params":{"link":"photoshop-1","action":"set-tool","params":{"tool":"brush"},"timeout_ms":5000}}
{"type":"host_call","id":"c6","method":"companion_links","params":{}}
{"type":"host_call","id":"d1","method":"device_attach","params":{"device_id":"AB12CD34","layout":"keys4x2-dials4","label":"Deck","model":"Example 8-key deck"}}
{"type":"host_call","id":"d2","method":"device_command","params":{"device_id":"AB12CD34","cmd":"deck_view_open","params":{"cols":4,"rows":3}}}
{"type":"host_call","id":"d3","method":"device_detach","params":{"device_id":"AB12CD34"}}
```

### `subscribe`

Replace the plugin's event subscriptions.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `events` | `string[]` | yes | `events` values; an empty list unsubscribes from everything. |

```json
{"type":"subscribe","events":["focus_changed"]}
{"type":"subscribe","events":["overlay_opened","overlay_closed","profiles_changed"]}
```

### `signal`

A signal the plugin declares has a new value. The host keeps the last one and checks it
against the declaration (an `enum` value outside its options is dropped). Needs `signals`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `signal` | `string` | yes | A manifest `signals[].id`. |
| `value` | `unknown` | yes | The value, shaped as the declaration says: a string, number or bool, or an array of them for a `multi` signal (`[]`: reported, nothing). |

```json
{"type":"signal","signal":"files.extension","value":["pdf","png"]}
```

### `signal_clear`

A signal the plugin declares has no value now (it does not apply, e.g. the window is not a
file manager). Unlike an empty value, a rule never holds on it, negated or not.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `signal` | `string` | yes | A manifest `signals[].id`. |

```json
{"type":"signal_clear","signal":"files.extension"}
```

### `setup_required`

The plugin's setup is no longer valid (an expired token…); the host asks the user again.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `reason` | `string` | no | Shown to the user. |

```json
{"type":"setup_required","reason":"demo token expired"}
```

### `companion`

Whether a companion the plugin works with (manifest `companions[].id`) is connected, for
companions that reach the plugin directly instead of through the companion hub. The host
shows it on the plugin page and on placed actions; it forgets it when the plugin stops.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The companion's id (`manifest.companions[].id`). |
| `connected` | `boolean` | yes |  |
| `detail` | `string` | no | Shown to the user, e.g. which browsers are connected or why the call failed. |

```json
{"type":"companion","id":"browser","connected":true,"detail":"Chrome, Firefox"}
{"type":"companion","id":"browser","connected":false}
```

## Companion → hub (layer 2)

A companion (an add-on inside another app) overlays NerveDeck's hub over a WebSocket on loopback: `ws://127.0.0.1:<port>/companion`, the port and a token in `companion-hub.json` in NerveDeck's data folder (ports 32150–32154). Its `hello` names the plugin it belongs to; the plugin sees it through the `companion_*` events and host calls. Companion protocol 1; same compatibility rules as the plugin protocol.

### `hello`

The first frame.

The body of a companion's `hello`: who it is and which plugin it belongs to.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `protocol` | `number` | yes | The companion protocol the companion speaks. |
| `plugin` | `string` | yes | The NerveDeck plugin this companion belongs to (its manifest id). |
| `instance` | `string` | yes | Stable per install / profile / window, so a reconnect replaces the old link. |
| `app` | `string` | yes | The app it lives in (`photoshop`, `blender`, `chrome`…). |
| `app_version` | `string` | no |  |
| `name` | `string` | no | What the user sees ("Photoshop 2026", "Chrome — Work"). |
| `version` | `string` | no | The companion's own version. |
| `features` | `string[]` | no | Optional companion behaviour, for the plugin to check. |
| `token` | `string` | no | `Discovery::token`, when the companion could read the discovery file. |

```json
{"type":"hello","protocol":1,"plugin":"photoshop","instance":"6f1c2b9e-ps-2026","app":"photoshop","app_version":"27.1.0","name":"Photoshop 2026","version":"1.0.0","features":["layers"],"token":"3b6e…"}
{"type":"hello","protocol":1,"plugin":"browser-plugin","instance":"a4d0-chrome-work","app":"chrome","features":[]}
```

### `ping`

Every `PING_EVERY_SECS`; answered `pong`.

No fields besides `type`.

```json
{"type":"ping"}
```

### `response`

The answer to a hub `request`.

The body of a companion's `response`: how an action went.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The `request` this answers. |
| `ok` | `boolean` | yes |  |
| `result` | `unknown` | no | When `ok`. |
| `error` | `string` | no | When not `ok`: a message for the user. |
| `unsupported` | `boolean` | no | When not `ok` because the app has no API for this action. |

```json
{"type":"response","id":"7","ok":true,"result":{"tool":"brush"}}
{"type":"response","id":"8","ok":false,"error":"No document is open"}
{"type":"response","id":"9","ok":false,"unsupported":true}
```

### `event`

Live state from the app (the current tool, the active layer…), for the plugin.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `event` | `string` | yes | Companion-specific name. |
| `payload` | `unknown` | no | Event-specific data. |

```json
{"type":"event","event":"tool_changed","payload":{"tool":"eraser"}}
```

## Hub → companion (layer 2)

### `ready`

`hello` was accepted; the link is up.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `protocol` | `number` | yes | The companion protocol the hub speaks. |
| `link` | `string` | yes | The id the plugin knows this link by. |
| `host_version` | `string` | yes |  |

```json
{"type":"ready","protocol":1,"link":"photoshop-1","host_version":"1.0.0"}
```

### `refused`

`hello` was refused; the hub closes the socket after this.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `reason` | `string` | yes | Why, for the companion's log or UI. |

```json
{"type":"refused","reason":"wrong token"}
```

### `pong`

The answer to `ping`.

No fields besides `type`.

```json
{"type":"pong"}
```

### `request`

Run an action in the app; answered by a `response` with the same `id`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes |  |
| `action` | `string` | yes | Companion-specific action id. |
| `params` | `unknown` | no |  |

```json
{"type":"request","id":"7","action":"set-tool","params":{"tool":"brush"}}
```

## Control client → NerveDeck (layer 3)

A local program drives NerveDeck over a Unix socket (`<runtime folder>/nervedeck/control.sock`) on macOS and Linux or a named pipe (`\\.\pipe\nervedeck-control-<user name>`) on Windows, one JSON object per line. Off by default (`controlApi.enabled` in settings). The first line is `hello` with the token from `control-token` in NerveDeck's data folder. Commands: `open_overlay`, `close_overlay`, `run_item`, `list_profiles`, `list_plugins`, `subscribe`, `list_items`. Control protocol 1.

### `hello`

The first line.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `protocol` | `number` | yes |  |
| `token` | `string` | yes | The contents of `TOKEN_FILE`, trimmed. |
| `client` | `string` | no | Who is calling, for NerveDeck's log ("obs-script", "raycast"). |
| `assistant` | `boolean` | no | This client acts for an AI assistant (NerveDeck's MCP server). NerveDeck then lists, opens and runs only profiles the user opened to assistants (`ProfileSummary::assistant`). |

```json
{"type":"hello","protocol":1,"token":"9f2c…","client":"obs-script"}
{"type":"hello","protocol":1,"token":"9f2c…","client":"nervedeck-mcp","assistant":true}
```

### `request`

Run a command; answered by a `response` with the same `id`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes |  |
| `cmd` | `string` | yes | A `commands` value. |
| `params` | `unknown` | no |  |

```json
{"type":"request","id":"1","cmd":"open_overlay","params":{"profile_id":"streaming"}}
{"type":"request","id":"2","cmd":"run_item","params":{"profile_id":"streaming","item_id":"mute-mic"}}
{"type":"request","id":"3","cmd":"run_item","params":{"profile_id":"streaming","item_id":"volume","value":40.0}}
{"type":"request","id":"4","cmd":"list_profiles","params":{}}
{"type":"request","id":"5","cmd":"subscribe","params":{"events":["overlay_opened","overlay_closed"]}}
{"type":"request","id":"6","cmd":"close_overlay","params":{}}
{"type":"request","id":"7","cmd":"list_plugins","params":{}}
{"type":"request","id":"8","cmd":"list_items","params":{"profile_id":"streaming"}}
```

## NerveDeck → control client (layer 3)

### `ready`

`hello` was accepted.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `protocol` | `number` | yes |  |
| `host_version` | `string` | yes |  |
| `commands` | `string[]` | yes | The `commands` this NerveDeck takes. |

```json
{"type":"ready","protocol":1,"host_version":"1.0.0","commands":["open_overlay","close_overlay","run_item","list_profiles","list_plugins","subscribe","list_items"]}
```

### `refused`

`hello` was refused; the connection closes after this.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `reason` | `string` | yes |  |

```json
{"type":"refused","reason":"wrong token"}
```

### `response`

The answer to a `request`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes |  |
| `ok` | `boolean` | yes |  |
| `result` | `unknown` | no |  |
| `error` | `string` | no |  |

```json
{"type":"response","id":"1","ok":true,"result":true}
{"type":"response","id":"4","ok":true,"result":[{"id":"default","name":"Default","default":true},{"id":"streaming","name":"Streaming","default":false,"assistant":true}]}
{"type":"response","id":"7","ok":true,"result":[{"id":"obs","name":"OBS Studio","version":"1.4.0","status":"running"}]}
{"type":"response","id":"8","ok":true,"result":[{"id":"mute-mic","label":"Mute Mic","kind":"toggle","plugin":"discord"},{"id":"volume","label":"Volume","kind":"slider","min":0.0,"max":100.0,"unit":"%"},{"id":"scene-live","label":"Live","kind":"button","plugin":"obs","folder":"Scenes"}]}
{"type":"response","id":"2","ok":false,"error":"no item \"mute-mic\" in overlay profile \"streaming\""}
```

### `event`

A subscribed host event.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `event` | `string` | yes |  |
| `payload` | `unknown` | no |  |

```json
{"type":"event","event":"overlay_opened","payload":{"profile_id":"streaming"}}
```

## Payloads

Typed contents of `event.payload`, `host_call.params` and `result.value`; see the event and host call names above.

### `ActionResult`

The body of a companion's `response`: how an action went.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The `request` this answers. |
| `ok` | `boolean` | yes |  |
| `result` | `unknown` | no | When `ok`. |
| `error` | `string` | no | When not `ok`: a message for the user. |
| `unsupported` | `boolean` | no | When not `ok` because the app has no API for this action. |

### `AppState`

The answer to the `app_state` host call.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `os` | `string` | yes | `windows`, `macos` or `linux`. |
| `host_version` | `string` | yes |  |
| `overlay_open` | `boolean` | yes | Whether the overlay is on screen. |

### `Control`

One place of a device layout's matrix.

No fields besides `type`.

### `DeviceAttach`

`params` of the `device_attach` host call.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `device_id` | `string` | yes | Stable for one physical device across plugging and restarts (its serial number, normally): the host keeps the device's profile settings under it. |
| `layout` | `string` | yes | The `id` of one of the manifest's `Devices.Layouts`; the host's profile type is then `<plugin id>:<layout>`. Or one of its `Devices.HostLayouts`, which is the profile type itself. |
| `label` | `string` | no | What the user sees in Devices: the model's name, e.g. what the plugin calls the device. |
| `model` | `string` | no | The device model, for logs and the Devices card. |

### `DeviceCommand`

`params` of the `device_command` host call.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `device_id` | `string` | yes | A device attached before. |
| `cmd` | `string` | yes | `deck_view_open` (the device wants its deck: it then gets `deck-view` / `deck-tiles` events), `deck_view_intent`, or an on-demand device's `deck_view_close`. Others are refused. |
| `params` | `unknown` | no | The command's params. A `deck_view_open` names the grid (`cols`, `rows`). A `deck_view_intent` is what the user did, in the contract's own events: `{"event": "keyDown", "payload": {"region": "keys", "coordinates": {"column": 0, "row": 0}}}`, then the same with `keyUp`; `dialRotate` (with `ticks`), `dialDown`, `dialUp` and `touchTap` for a dial or a key that holds one. Or `{"intent": "back"}`, `{"intent": "select_profile", "profile"}`, `{"intent": "swipe", "dir"}`. |

### `Discovery`

What the hub writes to `DISCOVERY_FILE`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `protocol` | `number` | yes |  |
| `port` | `number` | yes | The hub's loopback port. |
| `path` | `string` | yes | `WS_PATH`. |
| `token` | `string` | yes | Sent back in `hello.token`. A companion that can't read files (a browser extension) connects without it, from an extension origin. |

### `ItemSummary`

One item in `list_items`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The id `run_item` takes. |
| `label` | `string` | yes | The label the user sees on the overlay. |
| `kind` | `string` | yes | `button`, `toggle`, `slider`, `dynamic`, `multi` or `folder`. |
| `plugin` | `string` | no | The plugin that runs it; none for NerveDeck's own actions. |
| `folder` | `string` | no | The folder it sits in, by label (`Streaming / Scenes`); none at the top level. |
| `min` | `number` | no | A slider's range and unit: `run_item` takes a `value` in it. |
| `max` | `number` | no |  |
| `unit` | `string` | no |  |

### `LayoutDecl`

A layout a device plugin declares (manifest `device.profile_types[]`): which controls the device
has and where. Every layout is made of keys and dials, the dials optionally with a display strip.
The host draws the empty controls where the matrix puts them; the plugin draws what is in them.

A profile of the layout holds one item per control: the keys in reading order, then the dials.
A device names a key by its `column` / `row` in the matrix, and a dial by its number as `column`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | The layout's own id; the host's type id is `<plugin id>:<id>`, so two plugins can offer the same id and stay apart. |
| `label` | `string` | yes | Shown in the editor and Devices. |
| `matrix` | `Control[][]` | yes | The rows from the top down, each from the left. A row shorter than the widest is centred. |
| `screen` | `Size` | no | The device's whole display in px, when its keys and strip are one screen. A background for the device is cut down to this size. |
| `strip` | `Size` | no | The display strip alone in px: the size of a background made for the strip only. |

### `Link`

One connected companion, as the plugin sees it (`companion_connected`, `companion_links`).

| Field | Type | Required | Meaning |
|---|---|---|---|
| `link` | `string` | yes | The hub's id for this link; pass it to `companion_request`. |
| `instance` | `string` | yes |  |
| `app` | `string` | yes |  |
| `app_version` | `string` | no |  |
| `name` | `string` | no |  |
| `version` | `string` | no |  |
| `features` | `string[]` | no |  |

### `LinkEvent`

Payload of `companion_event`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `link` | `string` | yes |  |
| `event` | `string` | yes | The companion's event name. |
| `payload` | `unknown` | no |  |

### `LinkGone`

Payload of `companion_disconnected`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `link` | `string` | yes |  |

### `LinkRequest`

`params` of the `companion_request` host call.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `link` | `string` | no | A link from `companion_connected` / `companion_links`; absent: the most recently connected link of this plugin. |
| `action` | `string` | yes |  |
| `params` | `unknown` | no |  |
| `timeout_ms` | `number` | no | How long to wait for the companion (default 5000, at most 30000). |

### `ListItems`

`params` of `list_items`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `profile_id` | `string` | yes | A overlay profile id (`list_profiles`). |

### `Notify`

`params` of the `notify` host call.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `message` | `string` | yes | One short sentence. The host may shorten long text. |
| `level` | `string` | no | `info` (default) or `error`. Unknown values read as `info`. |

### `OnDemandClose`

`params` of `deck_view_close`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `session` | `number` | yes |  |

### `OnDemandKey`

| Field | Type | Required | Meaning |
|---|---|---|---|
| `session` | `number` | yes |  |
| `key` | `number` | yes | The Windows virtual key code: 1 to 8 (row or number pad), the arrows, Enter, Backspace or a modifier. No other key is passed on; Esc is the host's, which then sends `DISMISS`. |
| `down` | `boolean` | yes |  |

### `OnDemandOpen`

`params` of an on-demand device's `deck_view_open`, next to `cols` and `rows`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `session` | `number` | yes |  |
| `pointer` | `unknown[]` | no | Where the pointer is, as fractions (0 to 1) of its display's work area, for profile rules that depend on it. None when the plugin can't tell. |

### `OnDemandSession`

The payload of `TRIGGER_UP` and `DISMISS`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `session` | `number` | yes |  |

### `OnDemandSummon`

| Field | Type | Required | Meaning |
|---|---|---|---|
| `session` | `number` | yes |  |
| `hold` | `boolean` | yes | Held open: releasing the shortcut (`TRIGGER_UP`) chooses or closes. False: it stays open. |
| `held_modifiers` | `number[]` | no | The modifiers down now, as Windows virtual key codes (16 Shift, 17 Ctrl, 18 Alt, 91 Win / Cmd / Super): usually the shortcut's own. |

### `OpenOverlay`

`params` of the `open_overlay` host call.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `profile_id` | `string` | no | The overlay profile to show. Absent: the one the user's auto-open rules pick, as the overlay keybind does. |

### `OverlayOpened`

Payload of the `overlay_opened` event.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `profile_id` | `string` | yes | The profile the overlay shows. |

### `PluginSummary`

One plugin in `list_plugins`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes |  |
| `name` | `string` | yes |  |
| `version` | `string` | no |  |
| `status` | `string` | yes | `running`, `stopped`, `crashed`, `setup_required` or `outdated`. |

### `ProfileSummary`

One overlay profile in `list_profiles`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes |  |
| `name` | `string` | yes |  |
| `default` | `boolean` | no | The profile the overlay keybind opens when no auto-open rule matches. |
| `assistant` | `boolean` | no | The user lets AI assistants see and run this profile's items. |

### `RunItem`

`params` of `run_item`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `profile_id` | `string` | yes | A overlay profile id (`list_profiles`). |
| `item_id` | `string` | yes | The item's id in that profile (folders included). |
| `value` | `number` | no | For a slider: the value to set. |

### `SignalDecl`

One entry of a manifest's `signals`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | `string` | yes | `<namespace>.<name>`, lowercase. |
| `label` | `string` | yes | Shown in the rule editor. |
| `description` | `string` | no |  |
| `kind` | `SignalKind` | no |  |
| `multi` | `boolean` | no | The value is a set (an array): several files with different extensions are selected. |
| `options` | `SignalOption[]` | no | The allowed values of an `enum` signal. |
| `platforms` | `string[]` | no | OSes the signal exists on (`windows`, `macos`, `linux`). Empty: every OS. |

### `SignalKind`

What a signal's value is.

No fields besides `type`.

### `SignalOption`

One allowed value of an `enum` signal.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `value` | `string` | yes |  |
| `label` | `string` | no | Shown in the rule editor; defaults to `value`. |

### `Size`

A size in px.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `w` | `number` | yes |  |
| `h` | `number` | yes |  |

### `Subscribe`

`params` of `subscribe`.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `events` | `string[]` | yes | Event names; an empty list unsubscribes from everything. |
