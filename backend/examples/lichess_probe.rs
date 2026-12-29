//! The M0 probe (task 0.2 of `lichess-play`): what the tablet has to show before any sign-in code
//! is trusted. Not shipped; built by `make probe` like the packaged backend (armv7, `crt-static`).
//!
//! Usage: `lichess_probe [--port N] [--seconds N] [--no-listener]`
//!
//! It prints one `PROBE` line per check and sends no token or secret: the only request is an
//! anonymous `GET /api/puzzle/daily`. The own DNS resolver (task 2.1) does not exist yet, so the
//! resolver line reports the libc resolver only.

use std::io::{Read, Write};
use std::net::{TcpListener, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use paperchess::lichess::client::{ApiPath, Base, Client};
use paperchess::lichess::{LichessTimings, DEFAULT_URL};

fn main() {
    let mut port: u16 = 8765;
    let mut seconds: u64 = 120;
    let mut listener = true;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|v| v.parse().ok()).unwrap_or(port),
            "--seconds" => seconds = args.next().and_then(|v| v.parse().ok()).unwrap_or(seconds),
            "--no-listener" => listener = false,
            other => {
                eprintln!(
                    "unknown argument {other}; usage: lichess_probe [--port N] [--seconds N] [--no-listener]"
                );
                std::process::exit(2);
            }
        }
    }

    println!(
        "PROBE start: paperchess {} lichess_probe",
        env!("CARGO_PKG_VERSION")
    );
    clock();
    resolve_libc();
    println!(
        "PROBE resolve-own: not built yet (task 2.1 is conditional on this probe); only libc is reported"
    );
    tls();
    if listener {
        listen(port, seconds);
    }
    println!("PROBE end");
}

fn clock() {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("PROBE clock: {} UTC (unix {now})", utc(now));
    if now < 1_767_225_600 {
        // 2026-01-01: the app is newer than that, so an earlier date is certainly wrong.
        println!(
            "PROBE clock: WRONG, the date is before 2026-01-01; TLS will fail with a clock error"
        );
    }
}

/// `YYYY-MM-DD HH:MM:SS` from unix seconds (civil-from-days, proleptic Gregorian).
fn utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn resolve_libc() {
    match std::fs::read_to_string("/etc/resolv.conf") {
        Ok(t) => {
            let n = t
                .lines()
                .filter(|l| l.trim_start().starts_with("nameserver"))
                .count();
            println!("PROBE resolv.conf: readable, {n} nameserver line(s)");
        }
        Err(e) => println!("PROBE resolv.conf: not readable ({:?})", e.kind()),
    }
    let t = Instant::now();
    match ("lichess.org", 443).to_socket_addrs() {
        Ok(addrs) => {
            let v4: Vec<_> = addrs.filter(|a| a.is_ipv4()).collect();
            println!(
                "PROBE resolve-libc: OK, {} IPv4 address(es){} in {} ms",
                v4.len(),
                v4.first()
                    .map(|a| format!(", first {}", a.ip()))
                    .unwrap_or_default(),
                t.elapsed().as_millis()
            );
        }
        Err(e) => println!(
            "PROBE resolve-libc: FAILED ({:?}) after {} ms",
            e.kind(),
            t.elapsed().as_millis()
        ),
    }
}

fn tls() {
    let (Ok(base), Ok(path)) = (Base::parse(DEFAULT_URL), ApiPath::new("/api/puzzle/daily")) else {
        println!("PROBE tls: FAILED (internal: bad base or path)");
        return;
    };
    let client = Client::new(base, LichessTimings::default());
    let t = Instant::now();
    match client.get(&path, None) {
        Ok(reply) => println!(
            "PROBE tls: OK, GET /api/puzzle/daily answered {} with {} bytes in {} ms (bundled roots)",
            reply.status,
            reply.body.len(),
            t.elapsed().as_millis()
        ),
        // `NetError` carries a class only: never a URL, header or body.
        Err(e) => println!(
            "PROBE tls: FAILED, class {e:?} after {} ms; the app would say: {e}",
            t.elapsed().as_millis()
        ),
    }
}

/// The address this tablet uses towards the default route. A UDP `connect` sends nothing.
fn default_route_address() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

fn listen(port: u16, seconds: u64) {
    let l = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(e) => {
            println!(
                "PROBE listen: FAILED to bind 0.0.0.0:{port} ({:?})",
                e.kind()
            );
            return;
        }
    };
    let _ = l.set_nonblocking(true);
    println!("PROBE listen: open on 0.0.0.0:{port} for {seconds} s");
    match default_route_address() {
        Some(ip) => println!("PROBE listen: try on the phone (Wi-Fi): http://{ip}:{port}/"),
        None => println!("PROBE listen: no default route address found (no Wi-Fi?)"),
    }
    println!("PROBE listen: try on a computer (USB cable): http://10.11.99.1:{port}/");
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut seen = 0u32;
    while Instant::now() < end {
        match l.accept() {
            Ok((mut s, peer)) => {
                let _ = s.set_nonblocking(false);
                let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap_or(0);
                let head = buf.get(..n).unwrap_or(&[]);
                let line: String = head
                    .split(|&b| b == b'\r' || b == b'\n')
                    .next()
                    .unwrap_or(&[])
                    .iter()
                    .take(200)
                    .map(|&b| {
                        if (0x20..0x7f).contains(&b) {
                            b as char
                        } else {
                            '?'
                        }
                    })
                    .collect();
                seen += 1;
                println!("PROBE listen: request from {} : {line}", peer.ip());
                let body = "Paperchess probe\n";
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                println!("PROBE listen: accept failed ({:?})", e.kind());
                break;
            }
        }
    }
    println!("PROBE listen: closed after {seconds} s, {seen} request(s) seen");
}
