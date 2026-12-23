# M9018 AES70

Every parameter of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) as an AES70
object. AES70 is the Audio Engineering Society's control standard; its object model is OCA (Open Control Architecture).
"Fundamentally, OCA is a RPC protocol with event subscription capabilities" (libaes70.NET): a controller calls methods
on objects, and subscribes to their changes.

| Part | Folder | What it does |
|---|---|---|
| Device (back) | [rust/](rust/) | OCP.1 (Open Control Protocol 1) on TCP :9018: receives every Set, transmits every change |
| Face (front) | [web/](web/) | XTM: CONTROL → AES70: the DEVICE and OBJECTS modules |
| Controller | [controller/](controller/) | `ward-beck-aes70`: list, get, set, watch, verify any AES70 device |
| Library | [libaes70.NET/](libaes70.NET/) | [DeutscheSoft/libaes70.NET](https://github.com/DeutscheSoft/libaes70.NET) (MIT), a submodule, unchanged |

The library is a controller only, so the device is written here, in Rust, and the library drives and checks it.

## Use

```sh
git clone --recursive https://github.com/WardBeckSystems/M9018-AES70.WBSps.ca.git
ward-beck-aes70 localhost 9018 list faders/1/
ward-beck-aes70 localhost 9018 set faders/1/level -10
ward-beck-aes70 localhost 9018 watch faders/1/level
```

## Documents

- [docs/PROTOCOL.md](docs/PROTOCOL.md): the object tree, classes, methods, events and limits
- [docs/CONTROLLER.md](docs/CONTROLLER.md): every command of `ward-beck-aes70`
- [docs/INSTALL.md](docs/INSTALL.md): installing with the Tap, ports, settings
- [TEST.md](TEST.md): automated tests and the test by hand
