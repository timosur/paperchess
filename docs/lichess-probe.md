# The Lichess probe (M0)

Before any sign-in code is trusted, the tablet has to answer four questions (`openspec/changes/lichess-play`, design decision 0, tasks 0.2 and 0.3):

1. Is the tablet's **clock** right, and does **TLS** to `lichess.org` work with the roots bundled in the app?
2. Does **name resolution through libc** work in a **static** binary built like the packaged backend? (If it does, the own resolver of task 2.1 is dropped.)
3. Can a **phone on Wi-Fi** open a page served by the tablet?
4. Can a **computer on the USB cable** open it at `http://10.11.99.1:<port>/`?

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

The tablet must be on the same Wi-Fi as the phone. Over the USB cable the tablet is at `10.11.99.1` (reMarkable 1 and 2, and the USB port in its default `gadget` role); for the others use the address the tablet shows under Settings (USB or Wi-Fi) and put it in the commands below and in the USB check.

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

- on the **phone** (Wi-Fi): open the `http://<tablet Wi-Fi address>:8765/` that the probe prints;
- on the **computer** (USB): open `http://10.11.99.1:8765/`.

Each page answers `Paperchess probe`, and the probe prints `PROBE listen: request from <address> : GET / …` for each request. Paste back **every line that starts with `PROBE`**.

## Reading the result

| Line | Good | Consequence if not |
|---|---|---|
| `PROBE clock` | the right date and time (UTC) | fix the tablet's date; TLS fails with a clock error otherwise |
| `PROBE tls: OK` | the handshake works with the bundled roots | `class ClockWrong`: the date; `class Tls`: ask (design decision 0) |
| `PROBE resolve-libc: OK` | libc resolves `lichess.org` | `FAILED`: task 2.1 (own resolver) proceeds; the probe does not yet test it |
| `PROBE listen: request from …` from the phone and from the computer | both paths work | only one: the sign-in screen shows only that address; none: stop and ask |

The result goes into this file when the board member has run it (task 0.3).

## Result (M0)

2026-12-30 (reported by the board member, partial):

- The listener was reached from a **phone over Wi-Fi**.
- TLS, libc name resolution, own resolution and the USB listener: **pending** (the full `PROBE` lines are still to come).

Task 2.1 (own resolver) is not built until the libc result is known.

## Checks against the real Lichess

`make lichess-live` (`cargo test --test lichess_live -- --ignored`) re-checks the facts measured in planning against the real `lichess.org`: the `/oauth` answers for an `http` LAN, `ftp://` and `javascript:` `redirect_uri` (`303`, `400`, `403`) and an anonymous `GET /api/puzzle/next`. It sends anonymous requests only and is never part of `make check`.
