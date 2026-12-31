# M9018 AES70

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### M9018 AES70 Device and Objects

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

<!-- /made:blocks -->

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **M9018 AES70 Device** | EVERY PARAMETER AN AES70 OBJECT | [#discovery](https://xtm.wbsps.ca/#discovery) | new module | [wbs-aes70](https://github.com/WardBeckSystems/M9018-AES70.WBSps.ca/tree/main/rust/src) |
| **M9018 AES70 Objects** | NUMBER, PATH, CLASS AND VALUE | [#discovery](https://xtm.wbsps.ca/#discovery) | new module | [wbs-aes70](https://github.com/WardBeckSystems/M9018-AES70.WBSps.ca/tree/main/rust/src) |
<!-- /made:top -->

Every parameter of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) as an AES70
object. AES70 is the Audio Engineering Society's control standard; its object model is OCA (Open Control Architecture).
"Fundamentally, OCA is a RPC protocol with event subscription capabilities" (libaes70.NET): a controller calls methods
on objects, and subscribes to their changes.

| Part | Folder | What it does |
|---|---|---|
| Device (back) | [rust/](rust/) | OCP.1 (Open Control Protocol 1) on TCP :9018: receives every Set, transmits every change |
| Face (front) | [web/](web/) | XTM: NMOS → AES70: the DEVICE and OBJECTS modules |
| Controller | [controller/](controller/) | `ward-beck-aes70`: list, get, set, watch, verify any AES70 device |
| Library | [libaes70.NET](https://github.com/DeutscheSoft/libaes70.NET) | [DeutscheSoft/libaes70.NET](https://github.com/DeutscheSoft/libaes70.NET) (MIT), a submodule, unchanged |

The library is a controller only, so the device is written here, in Rust, and the library drives and checks it.

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

### M9018 AES70 Device

#### What it is for

This module lets AES70 controllers read and set the console. AES70 is the control standard of the Audio Engineering Society, also known as OCA (Open Control Architecture). Use it to connect a controller and to permit or stop its changes.

#### How it works

The Audio Tap is an AES70 device on TCP (Transmission Control Protocol) port 9018. It uses the protocol OCP.1. Each parameter is one object, and each Tap module is one block of objects. The device announces itself on Bonjour as \_oca.\_tcp. Changes go to the controllers that asked for them every 100 ms.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **CONTROL** | Permits controllers to set values. When it is off, they can only read. The key lights while it is on. It starts on. |
| 2 | **PORT** | Shows the port that a controller joins: 9018. SHUT means that the port is not open. |
| 3 | **Network line** | Shows THE NETWORK · BONJOUR, or THIS COMPUTER ONLY. |
| 4 | **Counts** | OBJECTS is the number of parameters. BLOCKS is the number of Tap modules. CONTROLLERS is the number of controllers that are connected. |

#### How to connect a controller

1. Push CONTROL until it lights, if the controller must change values.
2. Look for the Tap in the device list of the controller.
3. If it is not there, type the address of this computer and port 9018.
4. Look at CONTROLLERS.

**Result:** CONTROLLERS counts up, and the controller shows the objects.

#### How to stop all changes from outside

1. Push CONTROL until it is dark.
2. Set a value with the controller.

**Result:** The controller can still read, but its change is refused.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The PORT line shows NO TAP. | The Audio Tap does not run on this computer. | Start the Ward-Beck Audio Tap on this computer. If you do not have it, push the NO TAP screen to download it. |
| The module shows NOT SERVED: THE PORT IS TAKEN. | Another program on this computer uses port 9018. | Stop that program, or start the Tap with another port in WBS\_AES70\_PORT. |
| The controller gets PermissionDenied. | CONTROL is off. | Push CONTROL until it lights. |
| The controller finds no device. | The line shows THIS COMPUTER ONLY, or the controller uses UDP or a secure connection. | Install the Tap with a profile that announces. Set the controller to normal OCP.1 on TCP. |

#### Good to know

- At most 32 controllers can be connected at the same time.
- The standard permits locks and matrices, but this device has none.

### M9018 AES70 Objects

#### What it is for

This wide module lists the AES70 objects of the Audio Tap with their number, path and value. Use it to find the object that a controller must use. AES70 is the control standard of the Audio Engineering Society.

#### How it works

The list shows the parameters that have your text in their path. It reads the values once a second. The number of an object comes from its path, so it is the same after a restart.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **PATH** | Takes a part of a path. The list starts with faders/1/. Capitals and small letters must be the same. An empty box shows all objects. |
| 2 | **Total line** | Shows how many objects match, and how many are SHOWN. The list has room for 300. |
| 3 | **Object list** | Shows the number, the path and the value of each object. Hold the pointer on a line to read its class. |

#### How to find the number of a parameter

1. Type a part of the path in PATH, such as faders/3/.
2. Look for the line of the parameter.
3. Move the control on the console to be sure.
4. Type the number in the controller.

**Result:** The value in the list and in the controller follow the control.

#### How to check a change from a controller

1. Type the path of the object in PATH.
2. Set a value with the controller.
3. Look at the value in the list.

**Result:** The list shows the new value within one second.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The total line shows 0 OBJECTS. | No path has your text. | Type less text, in small letters. Do not put a / at the start. |
| The list is empty and has no total. | The Audio Tap does not run. | Look at the PORT line of AES70 DEVICE. |
| The object that you look for is not in a long list. | More than 300 objects match. | Type more of the path. |
<!-- /made:manual -->

## How to use

<!-- made:use -->
Open the XTM at [#discovery](https://xtm.wbsps.ca/#discovery). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

**M9018 AES70 Device**

1. WATCH the address your controller joins.
2. PUSH CONTROL to let controllers set values.
3. WATCH the count go up.

**M9018 AES70 Objects**

1. TYPE part of a path.
2. TYPE that path in your controller.
3. WATCH the objects and values.
<!-- /made:use -->

```sh
git clone --recursive https://github.com/WardBeckSystems/M9018-AES70.WBSps.ca.git
ward-beck-aes70 localhost 9018 list faders/1/
ward-beck-aes70 localhost 9018 set faders/1/level -10
ward-beck-aes70 localhost 9018 watch faders/1/level
```

## Ins and outs

<!-- made:io -->
M9018: in: data only, no audio; out: data only, no audio.

M9018: in: data only, no audio; out: nothing.
<!-- /made:io -->

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-aes70`](https://github.com/WardBeckSystems/M9018-AES70.WBSps.ca/tree/main/rust/src)

<details>
<summary>37 public items</summary>

| Public item | What it does |
|---|---|
| `fn plug()` | Plug AES70 into the host. |
| `const DEVICE_MANAGER: u32 = 1` (`tree`) | – |
| `const SUBSCRIPTION_MANAGER: u32 = 4` (`tree`) | – |
| `const ROOT: u32 = 100` (`tree`) | – |
| `struct Tree` (`tree`) | The tree of the parameters that the Tap serves now. |
| `fn new(parameters: impl Iterator<Item = Param>) -> Tree` (`tree`, `Tree`) | – |
| `fn class_of(kind: &Kind) -> &'static [u16]` (`tree`) | The class of a parameter's object. |
| `fn encode(kind: &Kind, value: &Value) -> Writer` (`tree`) | The value of a parameter as AES70 writes it. |
| `fn property_of(kind: &Kind) -> (u16, u16)` (`tree`) | The property that a change of this kind of parameter reports: the switch position, or the actuator setting. |
| `fn decode(kind: &Kind, parameters: &[u8]) -> Result<Value, Status>` (`tree`) | The value that a Set command carries, as the registry takes it. |
| `fn call(tree: &Tree, target: u32, method: (u16, u16), parameters: &[u8], device_name: &str, read: &dyn Fn(&str) -> Value, write: &dyn Fn(&Param, Value) -> Result<(), Status>) -> Result<(u8, Vec<u8>), Status>` (`tree`) | What a command asks of the tree. |
| `const SYNC: u8 = 0x3b` (`wire`) | The first byte of each message. |
| `enum Status` (`wire`) | The status byte of a response. |
| `struct Command` (`wire`) | One command of a controller. |
| `struct Writer(pub Vec<u8>)` (`wire`) | Writes the values of a parameter block or of event data. |
| `fn byte(mut self, value: u8) -> Self` (`wire`, `Writer`) | – |
| `fn short(mut self, value: u16) -> Self` (`wire`, `Writer`) | – |
| `fn long(mut self, value: u32) -> Self` (`wire`, `Writer`) | – |
| `fn float(self, value: f32) -> Self` (`wire`, `Writer`) | – |
| `fn string(mut self, value: &str) -> Self` (`wire`, `Writer`) | A string: the number of code points, then the UTF-8 (Unicode Transformation Format, 8 bit) bytes. |
| `struct Reader<'bytes>(pub &'bytes [u8])` (`wire`) | Reads the values of a parameter block. |
| `fn take(&mut self, count: usize) -> Option<&'bytes [u8]>` (`wire`, `Reader`) | – |
| `fn byte(&mut self) -> Option<u8>` (`wire`, `Reader`) | – |
| `fn short(&mut self) -> Option<u16>` (`wire`, `Reader`) | – |
| `fn long(&mut self) -> Option<u32>` (`wire`, `Reader`) | – |
| `fn float(&mut self) -> Option<f32>` (`wire`, `Reader`) | – |
| `fn string(&mut self) -> Option<String>` (`wire`, `Reader`) | – |
| `fn message(kind: u8, count: u16, records: &[u8]) -> Vec<u8>` (`wire`) | Frames `count` records of one kind as one message. |
| `fn take(received: &mut Vec<u8>) -> Result<Option<(u8, u16, Vec<u8>)>, &'static str>` (`wire`) | Takes the first whole message of `received`: (kind, count, records). |
| `fn commands(count: u16, records: &[u8]) -> Option<Vec<Command>>` (`wire`) | Reads the commands of one message. |
| `fn response(handle: u32, status: Status, parameter_count: u8, data: &[u8]) -> Vec<u8>` (`wire`) | One response message. |
| `fn keepalive(interval: &[u8]) -> Vec<u8>` (`wire`) | A keep-alive with the interval as the controller said it (2 bytes: seconds; 4 bytes: milliseconds). |
| `fn notification_second(emitter: u32, data: &[u8]) -> Vec<u8>` (`wire`) | A notification of the second event model: (emitter, event level, event index), no exception, the data. |
| `fn notification_first(subscriber: (u32, u16, u16), context: &[u8], emitter: u32, data: &[u8]) -> Vec<u8>` (`wire`) | A notification of the first event model: the subscriber's object and method, its context, the event, the data. |
| `fn port() -> u16` | The port: WBS_AES70_PORT, else 9018. |
| `fn control() -> bool` | CONTROL: a Set works only while it is on. |
| `fn serve_on(listener: std::net::TcpListener)` | Serves a listener that the caller bound, without the announcement. |

</details>

### Face

| Export | File | What it is |
|---|---|---|
| `class Aes70View` | [web/index.ts](web/index.ts) | The AES70 DEVICE and AES70 OBJECTS modules. |

`data-*` handles (the code looks for them): `data-aes70`, `data-aes70-counts`, `data-aes70-filter`, `data-aes70-list`, `data-aes70-port`, `data-aes70-total`, `data-aes70-where`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-rack-break`, `data-rack-group`, `data-rack-units`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-aes70` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/AES70.WBSps.ca`. It builds there, not alone. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-aes70 = { path = "../../AES70.WBSps.ca/rust" }
```

Build and test:

```sh
git clone --recurse-submodules https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
cargo test -p wbs-aes70

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

## Reuse it

<!-- made:reuse -->
- **As a Tap plugin**: `wbs-aes70` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a face**: the XTM mounts this repo as `AES70.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/views/discovery-view.ts`):

  ```ts
  import { Aes70View } from '../../AES70.WBSps.ca/web';
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs AES70.WBSps.ca
```
<!-- /made:test -->

## Install

The Audio Tap contains the device. Install the Tap, then start a controller.

```sh
git clone --recursive https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap.git
bash Ward-Beck-Audio-Tap/linux/install.sh
```

The installer also installs `ward-beck-aes70` when .NET is present. See [docs/INSTALL.md](docs/INSTALL.md).

## HTTP (Hypertext Transfer Protocol) API (application programming interface)

The Tap serves these paths on port 8467.

| Request | Body or query | Reply |
|---|---|---|
| `GET /api/aes70` | none | `{port, serving, local_only, control, objects, modules, controllers}` |
| `GET /api/aes70/objects` | `?filter=words` | `{total, objects: [{number, path, class, value}]}` (maximum 300 objects) |
| `POST /api/aes70` | `{"control": false}` | the same reply as `GET /api/aes70` |

`filter` selects the objects whose path contains the text. `control` is the only setting.

## MIDI (Musical Instrument Digital Interface) 2.0

The draft profile is in [midi/README.md](midi/README.md) and [midi/profile.json](midi/profile.json).
`midi2_profiles.py` writes these files. Do not edit them.

## Files

| File | Job |
|---|---|
| `rust/src/lib.rs` | port, CONTROL, network binding, Bonjour announcement, replies |
| `rust/src/plugin.rs` | Tap plugin: `/api/aes70` paths |
| `rust/src/server.rs` | TCP (Transmission Control Protocol) server, subscriptions, change events |
| `rust/src/tree.rs` | object tree, classes, methods |
| `rust/src/wire.rs` | OCP.1 byte format |
| `rust/examples/demo_device.rs` | example device for a test without the Tap |
| `web/index.ts`, `web/aes70.css` | XTM face |
| `controller/Program.cs` | `ward-beck-aes70` controller |

## Documents

- [docs/PROTOCOL.md](docs/PROTOCOL.md): the object tree, classes, methods, events and limits
- [docs/CONTROLLER.md](docs/CONTROLLER.md): every command of `ward-beck-aes70`
- [docs/INSTALL.md](docs/INSTALL.md): installing with the Tap, ports, settings
- [TEST.md](TEST.md): automated tests and the test by hand

## Test this repository alone

A clone of this repository is enough: the shared crates come from git.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```

## Licence

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
