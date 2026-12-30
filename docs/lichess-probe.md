# The Lichess probe (M0)

Before any sign-in code is trusted, the tablet has to answer three questions (`openspec/changes/lichess-play`, design decision 0, tasks 0.2 and 0.3):

1. Is the tablet's **clock** right, and does **TLS** to `lichess.org` work with the roots bundled in the app?
2. Does **name resolution through libc** work in a **static** binary built like the packaged backend? (If it does, the own resolver of task 2.1 is dropped — it did, see Result.)
3. Can a **phone on Wi-Fi** open a page served by the tablet?

The probe is `backend/examples/lichess_probe.rs`. It is not part of the package. It sends one anonymous request (`GET /api/puzzle/daily`), no token, and prints one `PROBE` line per check.

## Build

```sh
make probe     # build/probe/armv7/lichess_probe and build/probe/aarch64/lichess_probe
```

Both are static ELF files, built like `make package` builds the backend (release, `crt-static`, the cross toolchain). The result of the probe holds only for a build made this way; run it again if the release build moves to the Toltec image.

| Tablet | Binary |
|---|---|
| reMarkable 1, reMarkable 2 | `build/probe/armv7/lichess_probe` |
| Paper Pro, Paper Pro Move, Paper Pure | `build/probe/aarch64/lichess_probe` |

## Run it on the tablet

The tablet must be on the same Wi-Fi as the phone. **Sign-in works over Wi-Fi only** (board decision 2026-12-30): the USB cable is used here only to copy the probe and open a shell, `10.11.99.1` being the tablet's usual address over it (reMarkable 1 and 2); for the others use the address the tablet shows under Settings.

```sh
# reMarkable 1 or 2
scp build/probe/armv7/lichess_probe root@10.11.99.1:/home/root/
ssh root@10.11.99.1 '/home/root/lichess_probe --port 8765 --seconds 180'

# Paper Pro, Paper Pro Move, Paper Pure
scp build/probe/aarch64/lichess_probe root@<tablet address>:/home/root/
ssh root@<tablet address> '/home/root/lichess_probe --port 8765 --seconds 180'
```

Options: `--port N` (default 8765), `--seconds N` (how long the listener stays open, default 120), `--no-listener`.

While it prints `PROBE listen: open on …` (the checks before it can take up to about 40 s if resolution or TLS fail):

- on the **phone** (Wi-Fi): open the `http://<tablet Wi-Fi address>:8765/` that the probe prints.

Each page answers `Paperchess probe`, and the probe prints `PROBE listen: request from <address> : GET / …` for each request. Paste back **every line that starts with `PROBE`**.

## Reading the result

| Line | Good | Consequence if not |
|---|---|---|
| `PROBE clock` | the right date and time (UTC) | fix the tablet's date; TLS fails with a clock error otherwise |
| `PROBE tls: OK` | the handshake works with the bundled roots | `class ClockWrong`: the date; `class Tls`: ask (design decision 0) |
| `PROBE resolve-libc: OK` | libc resolves `lichess.org` | `FAILED`: task 2.1 (own resolver) proceeds; the probe does not yet test it |
| `PROBE listen: request from …` from the phone | the Wi-Fi path works | stop and ask |

The result goes into this file when the board member has run it (task 0.3).

## Result (M0)

Run by the board member on 2026-12-30 on a **reMarkable 2 (armv7 probe)**. Output, verbatim:

```
PROBE start: paperchess 0.1.0 lichess_probe
PROBE clock: 2026-12-30 07:08:46 UTC (unix 1798614526)
PROBE resolv.conf: readable, 2 nameserver line(s)
PROBE resolve-libc: OK, 2 IPv4 address(es), first 172.66.163.69 in 6 ms
PROBE resolve-own: not built yet (task 2.1 is conditional on this probe); only libc is reported
PROBE tls: OK, GET /api/puzzle/daily answered 200 with 722 bytes in 216 ms (bundled roots)
PROBE listen: open on 0.0.0.0:8765 for 600 s
PROBE listen: try on the phone (Wi-Fi): http://192.168.1.102:8765/
PROBE listen: try on a computer (USB cable): http://10.11.99.1:8765/
PROBE listen: request from 192.168.1.16 : GET / HTTP/1.1
PROBE listen: request from 192.168.1.16 : GET / HTTP/1.1
PROBE listen: request from 192.168.1.16 : GET /favicon.ico HTTP/1.1
```

(The USB line is from the probe build that was run; the current probe no longer prints it.)

What it shows:

- The clock was right and **TLS** to `lichess.org` works with the bundled roots (200 in 216 ms).
- **libc name resolution works** in the static armv7 probe, so **task 2.1 (own resolver) is dropped**.
- A **phone on Wi-Fi** (192.168.1.16) reached the tablet's listener.
- The **USB path was not tried**, and the board member decided that sign-in is **Wi-Fi only**: no USB address is shown or supported.
- This is the **reMarkable 2 (armv7 probe)**. The **aarch64 probe** (Paper Pro, Paper Pro Move, Paper Pure) has **not been run on a device**.

## Checks against the real Lichess

`make lichess-live` (`cargo test --test lichess_live -- --ignored`) re-checks the facts measured in planning against the real `lichess.org`: the `/oauth` answers for an `http` LAN, `ftp://` and `javascript:` `redirect_uri` (`303`, `400`, `403`) and an anonymous `GET /api/puzzle/next`. It sends anonymous requests only and is never part of `make check`.
