# Block diagrams: AES70.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## M9018 AES70 Device and Objects

Read from: [rust/src/lib.rs](rust/src/lib.rs), [rust/src/server.rs](rust/src/server.rs), [rust/src/wire.rs](rust/src/wire.rs), [rust/src/tree.rs](rust/src/tree.rs), [rust/src/plugin.rs](rust/src/plugin.rs), [web/index.ts](web/index.ts)

```mermaid
flowchart LR
    M9018__announce(["BONJOUR"])
    M9018__tcp(["TCP 9018"])
    M9018__decode["OCP.1 DECODE"]
    M9018__watch>"KEEP ALIVE"]
    M9018__dispatch{{"COMMAND DISPATCH"}}
    M9018__tree[("OBJECT TREE")]
    M9018__control{{"CONTROL SWITCH"}}
    M9018__registry[("PARAMETER REGISTRY")]
    M9018__subscriptions[("SUBSCRIPTIONS")]
    M9018__changes>"CHANGE POLL"]
    M9018__reply(["RESPONSE / NOTIFY"])
    M9018__status(["STATUS API"])
    M9018__tcp --> M9018__decode
    M9018__decode --> M9018__dispatch
    M9018__dispatch --> M9018__tree
    M9018__announce -.-> M9018__tcp
    M9018__decode -.-> M9018__watch
    M9018__watch -.-> M9018__tcp
    M9018__dispatch --> M9018__subscriptions
    M9018__tree --> M9018__control
    M9018__control --> M9018__registry
    M9018__registry --> M9018__tree
    M9018__registry --> M9018__changes
    M9018__tree --> M9018__reply
    M9018__subscriptions -.-> M9018__changes
    M9018__changes --> M9018__reply
    M9018__tree --> M9018__status
    M9018__status -.-> M9018__control
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| BONJOUR | output | Announces _oca._tcp while the install profile serves the network; else TCP listens on 127.0.0.1 only | – |
| TCP 9018 | input | OCP.1 on TCP port 9018 (WBS_AES70_PORT), at most 32 controllers, a taken port is tried again | – |
| OCP.1 DECODE | processor | Sync byte 0x3B, messages at most 1 MiB; commands, commands wanting a response, keep-alives | – |
| KEEP ALIVE | detector | Closes a controller silent for 3 keep-alive intervals, at most 600 s | – |
| COMMAND DISPATCH | switch | By target object: 1 device manager, 4 subscription manager, 100 root, a module block or a parameter | – |
| OBJECT TREE | store | One block per module, one object per parameter, numbers hashed from the path (FNV-1a); rebuilt when the count changes | – |
| CONTROL SWITCH | switch | Writes need CONTROL on (default on, saved in aes70.json) and a peer allowed by WBS_CONTROL_PEERS | – |
| PARAMETER REGISTRY | store | The Tap's parameters: get and set by path | – |
| SUBSCRIPTIONS | store | Per controller: PropertyChanged of one object, first or second event model | – |
| CHANGE POLL | detector | Every 100 ms reads the parameters changed since the last revision | – |
| RESPONSE / NOTIFY | output | Encodes responses, notifications and keep-alives back on the controller's TCP stream | – |
| STATUS API | output | GET /api/aes70 counts; GET /api/aes70/objects first 300 matches; POST {control} | – |

## Parameters in no block

- `aes70/control`
