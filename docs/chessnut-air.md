# Chessnut Air on the reMarkable 2

Tried on 2026-12-28 with reMarkable OS 3.29.1 (kernel 5.4.70), the board switched on and connected with only a USB-C cable. `chessnut-air-probe.sh` repeats the test.

## Connection

- The tablet's USB port is a gadget by default. Writing `host` to the `role` file of `ci_hdrc.0` (`/sys/devices/soc0/soc/30800000.aips-bus/30b20000.usb/ci_hdrc.0/role`) makes it a host; the board appeared within 2 seconds. Writing `gadget` switches back, and so does a restart. No external power was needed.
- In host mode the tablet does not charge or transfer files over USB (reported by others, not measured).
- The board is a HID device, `2d80:8002`, interface 0, interrupt endpoints `0x81` (in) and `0x01` (out), 64 bytes.
- The kernel has no `hidraw`. Use `usbfs` (`/dev/bus/usb/...`): detach `usbhid`, claim interface 0, read and write the endpoints, then release and reattach.

## Messages

The first byte is the report ID, the second the length of what follows. Source: [Chessnut's description](https://github.com/chessnutech/Chessnut_eBoards) for Bluetooth; the same messages work over USB.

| Message | Bytes |
|---|---|
| Start sending positions | `21 01 00` |
| Position, about 10 per second | `01`, length (`3d` over USB), 32 bytes with two squares each, then 29 more bytes (meaning unknown) |
| Ask for the battery | `29 01 00` |
| Battery | `2a 02`, percent (bit 7: charging), reserved |
| LEDs | `0a 08`, then 8 bytes, one per rank from 8 to 1, bits from h to a |

Squares run h8, g8 … a8, h7 … a1, the lower four bits first. Values: 0 empty, 1 q, 2 k, 3 b, 4 p, 5 n, 6 R, 7 P, 8 r, 9 B, 10 N, 11 Q, 12 K. The starting position was read as `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR`.

## Watch out for

- One reading briefly missed a rook. Accept a position only once it has been stable.
- Right after connecting, the board once sent nothing. Send the start message again until positions arrive.
- The battery message also arrives without asking.

## Not known yet

- The order of the LED bytes and bits. The lights work, but the tested pattern (corners and centre) looks the same from every side. Light a single square such as a2 to check it.
- Battery use over a whole game; the board fell from 33 % to 25 % during about 20 minutes of tests.
- What happens when the tablet sleeps with the board connected.
