# Test: AES70

## Automated

From a clone of this repository alone: `node test/run.mjs` (it fetches the shell that
[module-interface.json](module-interface.json) names and writes `test/results/`; the guide is "Test a module" in the XTM's
[docs/SDK.md](https://github.com/WardBeckSystems/XTM.WBSps.ca/blob/main/docs/SDK.md#test-a-module)).

In the Tap: `cargo test -p wbs-aes70` (framing, strings, every parameter kind read and written, stable numbers, limits)
and `cargo test -p wbs-x-control-protocols` (every parameter of every video plugin has its AES70 object).

From the XTM: `node tools/module-test.mjs AES70.WBSps.ca`.

## With the library

```sh
cargo run -p wbs-aes70 --example demo_device &
dotnet build controller -c Release
W="dotnet controller/bin/Release/net8.0/ward-beck-aes70.dll 127.0.0.1 9118"
$W verify                  # 5 objects, 0 failed
$W set demo/level -6.5     # -6.5
$W set demo/shape SHELF    # SHELF
$W set demo/level 99       # ParameterOutOfRange
```

## By hand

1. XTM: NMOS → AES70. DEVICE reads `PORT 9018`.
2. OBJECTS: PATH `faders/1/`: the objects show with their values.
3. `ward-beck-aes70 localhost 9018 set faders/1/level -10`: the fader moves.
4. CONTROL off, set again: `PermissionDenied`.

Last test by hand: not recorded.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```
