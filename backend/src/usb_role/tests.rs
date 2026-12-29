use super::*;
use std::fs;

fn role_file(initial: &str) -> (PathBuf, UsbRole) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("pc-role-{}-{n}", std::process::id()));
    fs::write(&path, initial).unwrap();
    (path.clone(), UsbRole::new(path))
}

#[test]
fn gadget_and_host_are_written_whole() {
    let (path, role) = role_file("host");
    role.gadget().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "gadget");
    role.host().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "host");
    // Shorter over longer leaves nothing behind.
    role.gadget().unwrap();
    role.host().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "host");
    let _ = fs::remove_file(path);
}

#[test]
fn a_missing_role_file_is_an_error_and_is_not_created() {
    let path = std::env::temp_dir().join(format!("pc-role-missing-{}", std::process::id()));
    let _ = fs::remove_file(&path);
    let role = UsbRole::new(&path);
    assert!(role.gadget().is_err());
    assert!(role.host().is_err());
    assert!(!path.exists());
}

#[test]
fn the_default_path_is_the_documented_one() {
    assert_eq!(
        DEFAULT_ROLE_PATH,
        "/sys/devices/soc0/soc/30800000.aips-bus/30b20000.usb/ci_hdrc.0/role"
    );
}
