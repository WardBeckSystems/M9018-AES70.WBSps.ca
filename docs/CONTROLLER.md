# ward-beck-aes70

The sending side, on [libaes70.NET](https://github.com/DeutscheSoft/libaes70.NET). It works with the Tap and with any
AES70 device that serves OCP.1 on TCP.

| Command | Does |
|---|---|
| `ward-beck-aes70 HOST PORT list [WORDS]` | every object: number, role, class; `WORDS` picks roles |
| `ward-beck-aes70 HOST PORT get ROLE` | one value |
| `ward-beck-aes70 HOST PORT set ROLE VALUE` | sends a value, then prints what the device says |
| `ward-beck-aes70 HOST PORT watch ROLE...` | prints each change until Control-C |
| `ward-beck-aes70 HOST PORT verify` | reads every object; exit 1 when one fails |

Numbers take a point (`-6.5`); on / off takes `true` or `false`; a list takes the name of its position.

Build: `dotnet build controller -c Release` (.NET SDK 8 or later; NuGet fetches one package, OneOf).
