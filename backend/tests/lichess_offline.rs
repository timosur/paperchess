//! `lichess-auth: Offline start without a token` and `The menu alone opens nothing`: until the
//! user signs in no network handle, thread or socket exists. One test in this file, because it
//! reads the process's own threads and descriptors.

use std::fs;

use paperchess::controller::{Controller, Settings};

fn network_threads() -> Vec<String> {
    let mut names = Vec::new();
    for e in fs::read_dir("/proc/self/task").expect("task dir").flatten() {
        let comm = fs::read_to_string(e.path().join("comm")).unwrap_or_default();
        if comm.trim().starts_with("li-") {
            names.push(comm.trim().to_string());
        }
    }
    names
}

fn sockets() -> usize {
    fs::read_dir("/proc/self/fd")
        .expect("fd dir")
        .flatten()
        .filter(|e| {
            fs::read_link(e.path())
                .map(|t| t.to_string_lossy().starts_with("socket:"))
                .unwrap_or(false)
        })
        .count()
}

#[test]
fn nothing_for_the_network_exists_until_sign_in() {
    let dir = std::env::temp_dir().join(format!("pc-offline-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("role"), "gadget").expect("role");
    std::env::set_var("PAPERCHESS_DATA_DIR", &dir);
    std::env::set_var("PAPERCHESS_USB_ROLE", dir.join("role"));
    std::env::set_var("PAPERCHESS_USB_SYSFS", dir.join("sys"));
    std::env::set_var("PAPERCHESS_USB_DEVFS", dir.join("dev"));
    std::env::set_var("PAPERCHESS_ENGINE", "/nonexistent/engine");
    std::env::remove_var("PAPERCHESS_LICHESS_URL");

    let sockets_before = sockets();
    // Offline start without a token: no thread, no socket, no handle.
    let mut c = Controller::new(Settings::from_env());
    assert_eq!(c.net_created(), 0);
    assert!(c.net().is_none() && c.net_fd().is_none());
    assert!(c.poll_net().is_empty());
    assert_eq!(network_threads(), Vec::<String>::new());
    assert_eq!(sockets(), sockets_before);

    // The menu (and any other offline command) opens nothing either.
    for cmd in [
        r#"{"cmd":"state"}"#,
        r#"{"cmd": "back"}"#,
        r#"{"cmd":"state"}"#,
    ] {
        c.handle_command(cmd);
        assert!(c.poll_net().is_empty());
        let _ = c.wait();
    }
    assert_eq!(c.net_created(), 0);
    assert_eq!(network_threads(), Vec::<String>::new());
    assert_eq!(sockets(), sockets_before);

    // The control: the way the sign-in will create a handle does show up, so the checks above
    // can see what they look for.
    c.ensure_net().expect("a handle");
    assert_eq!(c.net_created(), 1);
    c.ensure_net().expect("the same handle");
    assert_eq!(c.net_created(), 1, "one handle, not one per call");
    // A new thread names itself once it runs: wait for it (the negative checks above do not race).
    let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while network_threads() != vec!["li-api".to_string()] && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(network_threads(), vec!["li-api".to_string()]);
    assert!(c.net_fd().is_some());

    c.shutdown();
    let _ = fs::remove_dir_all(&dir);
}
