# The AES70 device

## Transport

| | |
|---|---|
| Protocol | OCP.1 (Open Control Protocol 1), the binary form of AES70 |
| Port | TCP 9018 (`WBS_AES70_PORT`) |
| Discovery | Bonjour (DNS-SD, Domain Name System Service Discovery) `_oca._tcp`, `txtvers=1`, `protovers=1` |
| Network | every interface while the install profile announces; else 127.0.0.1 |
| Keep-alive | in seconds or milliseconds, as the controller asks; closed after three missed; a controller silent for 10 minutes is closed in any case |
| Controllers | at most 32 at a time; the next is closed |

## Object tree

| Object | Number | Class |
|---|---|---|
| Device manager | 1 | 1.3.1 |
| Subscription manager | 4 | 1.3.4 |
| Root block | 100 | 1.1.3 |
| One block for each module | from the module's name | 1.1.3 |
| One object for each parameter | from the parameter's path | by kind |

A number is the FNV-1a (Fowler–Noll–Vo) hash of the path, so it is the same after a restart. The role of an object is
the parameter's path; its label is the console's words.

## Classes

| Parameter kind | OCA class | Get | Set |
|---|---|---|---|
| on / off | OcaBooleanActuator 1.1.1.1.1 | 5.1 | 5.2 |
| number | OcaFloat32Actuator 1.1.1.1.10 (value, minimum, maximum) | 5.1 | 5.2 |
| text | OcaStringActuator 1.1.1.1.12 | 5.1, longest 5.3 | 5.2 |
| list | OcaSwitch 1.1.1.4 (position, minimum, maximum) | 4.1; names 4.3, 4.5 | 4.2 |
| action | OcaBooleanActuator; Set `true` fires, it reads `false` | 5.1 | 5.2 |

Also answered: class identification 1.1, lockable 1.2 (no), role 1.5, enabled 2.1, label 2.8, owner 2.10, block members
3.5 and 3.6.

## Events

PropertyChanged (event 1.1) of each parameter object: property 5.1 (actuators) or 4.1 (switch), the value, change type
"current changed". Both event models are served: AddSubscription (3.1, 3.2) and AddSubscription2 (3.8, 3.9). Changes go
out each 100 milliseconds.

## Status codes

| Status | When |
|---|---|
| BadONo | no such object |
| ParameterOutOfRange | a number outside the limits, a position that is not there |
| PermissionDenied | a Set while CONTROL is off |
| ProcessingFailed | the module refused the value |
| NotImplemented | any other method |

## Limits

- TCP only: no UDP (User Datagram Protocol), no secure OCP.1, no WebSocket.
- Parameters are actuators, read-only ones too: a Set of one answers ProcessingFailed.
- No locks, no matrices, no OCA EQ or dynamics classes: an equaliser band is its separate parameters.
- A subset of AES70, checked against libaes70.NET only; not certified.
