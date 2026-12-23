# Installing

The Tap has the device built in (crate `wbs-aes70`); nothing to install for it.

`linux/install.sh` of the Tap also installs the controller as `~/.local/bin/ward-beck-aes70` when `dotnet` is there:
from the release download (`aes70/`), else built from this repository. `linux/uninstall.sh` removes it.

| Setting | |
|---|---|
| `WBS_AES70_PORT` | the port (9018) |
| `WBS_AES70_LIVE=1` | serve every interface whatever the install profile says |
| CONTROL | `POST /api/aes70 {"control": false}`; saved in `aes70.json` beside the Tap's log; on by default |

The port is in the Tap's `linux/tap-ports.tsv` (profile `full`).

Try it without a Tap: `cargo run -p wbs-aes70 --example demo_device` (in the Tap's workspace), then
`ward-beck-aes70 127.0.0.1 9118 list`.

macOS and Windows: the device is part of the Tap; the installers there do not yet carry the controller.
