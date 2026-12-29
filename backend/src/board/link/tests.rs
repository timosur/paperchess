use super::*;
use crate::board::device::{FakeDevice, FakeOpener, FakeState, Step};
use crate::board::position::Battery;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

struct Role(PathBuf);

impl Role {
    fn new(initial: &str) -> Role {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("pc-role-{}-{n}", std::process::id()));
        fs::write(&path, initial).unwrap();
        Role(path)
    }

    fn get(&self) -> String {
        fs::read_to_string(&self.0).unwrap()
    }

    fn usb(&self) -> UsbRole {
        UsbRole::new(&self.0)
    }
}

impl Drop for Role {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// An opener the test keeps a handle of.
#[derive(Clone)]
struct Shared(Rc<RefCell<FakeOpener>>);

impl DeviceOpener for Shared {
    fn open(&mut self) -> Result<Box<dyn BoardDevice>, DeviceError> {
        self.0.borrow_mut().open()
    }
}

fn link(role: &Role, wait: Duration) -> (BoardLink, Shared) {
    let opener = Shared(Rc::new(RefCell::new(FakeOpener::new())));
    (
        BoardLink::new(role.usb(), Box::new(opener.clone()), wait, true),
        opener,
    )
}

fn board(opener: &Shared) -> Arc<Mutex<FakeState>> {
    let (device, state) = FakeDevice::new();
    opener.0.borrow_mut().devices.push_back(device);
    state
}

const LONG: Duration = Duration::from_secs(60);

// Spec scenario "Start after a crash"
#[test]
fn the_port_is_gadget_at_start_whatever_was_left() {
    let role = Role::new("host");
    let (link, _) = link(&role, LONG);
    assert_eq!(role.get(), "gadget");
    assert_eq!(link.phase(), Phase::Disconnected);
}

#[test]
fn a_role_file_that_cannot_be_written_is_not_fatal() {
    // Exists but cannot be written: a folder.
    let missing = UsbRole::new(std::env::temp_dir());
    let mut link = BoardLink::new(missing, Box::new(FakeOpener::new()), LONG, true);
    link.connect();
    assert_eq!(
        link.phase(),
        Phase::Disconnected,
        "no host: nothing to wait for"
    );
    link.disconnect();
    link.shutdown();
}

// Spec scenario "User connects the board" (the port half; the text is in the controller tests)
#[test]
fn connecting_writes_host_and_waits_for_the_board() {
    let role = Role::new("gadget");
    let (mut link, _) = link(&role, LONG);
    link.connect();
    assert_eq!(role.get(), "host");
    assert!(matches!(link.phase(), Phase::Connecting { .. }));
    // The board is not there yet: still waiting, nothing changed.
    assert!(!link.poll());
    assert!(matches!(link.phase(), Phase::Connecting { .. }));
    assert_eq!(role.get(), "host");
}

#[test]
fn the_board_that_appears_is_asked_to_send_and_the_first_report_connects() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, LONG);
    link.connect();
    let state = board(&opener);
    assert!(!link.poll(), "opened, nothing reported yet");
    assert_eq!(state.lock().unwrap().written, [START_SENDING.to_vec()]);
    state.lock().unwrap().reports.push_back(a_report());
    assert!(link.poll());
    assert_eq!(link.phase(), Phase::Connected);
    assert_eq!(role.get(), "host");
    assert!(!link.poll());
}

#[test]
fn connect_while_connecting_or_connected_does_nothing() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, LONG);
    link.connect();
    let Phase::Connecting { since } = link.phase() else {
        panic!()
    };
    link.connect();
    assert_eq!(link.phase(), Phase::Connecting { since });
    let state = board(&opener);
    state.lock().unwrap().reports.push_back(a_report());
    link.poll();
    link.connect();
    assert_eq!(link.phase(), Phase::Connected);
}

#[test]
fn disconnect_releases_the_device_and_writes_gadget() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, LONG);
    link.connect();
    let state = board(&opener);
    state.lock().unwrap().reports.push_back(a_report());
    link.poll();
    link.disconnect();
    assert!(state.lock().unwrap().closed);
    assert_eq!(role.get(), "gadget");
    assert_eq!(link.phase(), Phase::Disconnected);
    assert!(link.poll_fd().is_none());
}

// Spec scenario "Board unplugged" (the port and the phase), and "Device errors map to disconnect"
#[test]
fn a_device_error_at_any_point_is_a_disconnect_with_gadget() {
    for (read, write) in [(Some(Step::Reap), None), (None, Some(Step::Write))] {
        let role = Role::new("gadget");
        let (mut link, opener) = link(&role, LONG);
        link.connect();
        let state = board(&opener);
        state.lock().unwrap().fail_next_write = write;
        if read.is_some() {
            link.poll();
            state.lock().unwrap().reports.push_back(a_report());
            link.poll();
            assert_eq!(link.phase(), Phase::Connected);
            state.lock().unwrap().fail_next_read = read;
        }
        assert!(link.poll(), "the change is reported");
        assert_eq!(link.phase(), Phase::Disconnected);
        assert_eq!(role.get(), "gadget");
        assert!(state.lock().unwrap().closed);
    }
}

#[test]
fn a_board_that_never_appears_ends_in_gadget_after_the_wait() {
    let role = Role::new("gadget");
    let (mut link, _) = link(&role, Duration::from_millis(30));
    link.connect();
    assert!(!link.poll());
    std::thread::sleep(Duration::from_millis(50));
    assert!(link.poll());
    assert_eq!(link.phase(), Phase::Disconnected);
    assert_eq!(role.get(), "gadget");
}

#[test]
fn a_board_found_but_silent_ends_in_gadget_after_the_wait() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, Duration::from_millis(30));
    link.connect();
    let state = board(&opener);
    assert!(!link.poll());
    std::thread::sleep(Duration::from_millis(50));
    assert!(link.poll());
    assert_eq!(link.phase(), Phase::Disconnected);
    assert_eq!(role.get(), "gadget");
    assert!(state.lock().unwrap().closed);
}

#[test]
fn shutdown_and_drop_leave_gadget() {
    let role = Role::new("gadget");
    let (mut l, opener) = link(&role, LONG);
    l.connect();
    let state = board(&opener);
    l.poll();
    l.shutdown();
    assert_eq!(role.get(), "gadget");
    assert!(state.lock().unwrap().closed);

    let (mut l, _) = link(&role, LONG);
    l.connect();
    assert_eq!(role.get(), "host");
    drop(l);
    assert_eq!(role.get(), "gadget");
}

// Spec scenario "The USB port cannot be switched": the role "file" is a folder (writing it fails
// the same way a read-only file does, and it also fails for a user who is root), then a file.
#[test]
fn a_failed_host_write_is_reported_and_a_failed_gadget_write_is_retried_until_it_works() {
    let path = std::env::temp_dir().join(format!("pc-role-retry-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir(&path).unwrap();
    let mut link = BoardLink::new(UsbRole::new(&path), Box::new(FakeOpener::new()), LONG, true);
    assert!(link.gadget_pending(), "the start write failed");
    link.connect();
    assert!(link.host_failed());
    assert_eq!(link.phase(), Phase::Disconnected);
    // Within the second nothing is tried; the folder may become a file meanwhile.
    fs::remove_dir(&path).unwrap();
    fs::write(&path, "host").unwrap();
    assert!(!link.poll());
    assert_eq!(fs::read_to_string(&path).unwrap(), "host");
    assert!(link.gadget_pending());
    std::thread::sleep(RETRY_GADGET + Duration::from_millis(50));
    assert!(link.poll(), "the retry worked: a new state goes out");
    assert!(!link.gadget_pending());
    assert_eq!(fs::read_to_string(&path).unwrap(), "gadget");
    // The host failure goes with the next try or a disconnect.
    link.connect();
    assert!(!link.host_failed());
    assert_eq!(fs::read_to_string(&path).unwrap(), "host");
    let _ = fs::remove_file(&path);
}

// Spec scenario "A tablet without the role file": nothing is written, nothing is pending, and a
// file that appears later is left alone (the check is made once, at start).
#[test]
fn without_the_role_file_at_start_nothing_is_written_or_retried_or_connected() {
    let path = std::env::temp_dir().join(format!("pc-role-absent-{}", std::process::id()));
    let _ = fs::remove_file(&path);
    let mut link = BoardLink::new(
        UsbRole::new(&path),
        Box::new(FakeOpener::new()),
        LONG,
        path.exists(),
    );
    assert!(!link.available());
    assert!(!link.gadget_pending());
    link.connect();
    assert_eq!(link.phase(), Phase::Disconnected);
    assert!(!link.host_failed());
    link.shutdown();
    assert!(!path.exists());
    fs::write(&path, "host").unwrap();
    std::thread::sleep(RETRY_GADGET + Duration::from_millis(50));
    assert!(!link.poll());
    link.connect();
    link.shutdown();
    assert_eq!(fs::read_to_string(&path).unwrap(), "host");
    let _ = fs::remove_file(&path);
}

/// A report that decodes as a position.
fn a_report() -> Vec<u8> {
    use crate::board::position::{board_from_placement, encode_report};
    encode_report(&board_from_placement("8/8/8/8/8/8/8/K6k").unwrap()).to_vec()
}

#[test]
fn a_report_that_is_no_position_does_not_connect() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, LONG);
    link.connect();
    let state = board(&opener);
    state
        .lock()
        .unwrap()
        .reports
        .push_back(vec![0x2a, 0x02, 80, 0]); // a battery report
    state.lock().unwrap().reports.push_back(vec![9; 34]); // not a position
    assert!(!link.poll());
    assert!(matches!(link.phase(), Phase::Connecting { .. }));
    state.lock().unwrap().reports.push_back(a_report());
    assert!(link.poll());
    assert_eq!(link.phase(), Phase::Connected);
}

#[test]
fn only_a_batch_of_reports_is_read_per_look() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, LONG);
    link.connect();
    let state = board(&opener);
    for _ in 0..(MAX_REPORTS_PER_POLL * 2) {
        state
            .lock()
            .unwrap()
            .reports
            .push_back(vec![0x2a, 0x02, 80, 0]);
    }
    link.poll();
    assert_eq!(
        state.lock().unwrap().reports.len(),
        MAX_REPORTS_PER_POLL,
        "the rest waits for the next look"
    );
}

// ---- task 8.5: the connection lifecycle ----

#[test]
fn the_start_message_is_repeated_until_the_first_position_arrives() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, LONG);
    link.set_start_repeat(Duration::from_millis(20));
    link.connect();
    let state = board(&opener);
    link.poll(); // opened: the first start message
    for _ in 0..2 {
        std::thread::sleep(Duration::from_millis(30));
        assert!(!link.poll(), "silent so far");
    }
    assert_eq!(
        state.lock().unwrap().written,
        vec![START_SENDING.to_vec(); 3],
        "silent at first: three start messages"
    );
    // It answers after the third.
    state.lock().unwrap().reports.push_back(a_report());
    assert!(link.poll());
    assert_eq!(link.phase(), Phase::Connected);
    assert_eq!(link.take_positions().len(), 1);
    assert!(link.take_positions().is_empty());
    // Once positions come, the start message is not repeated.
    std::thread::sleep(Duration::from_millis(30));
    link.poll();
    assert_eq!(state.lock().unwrap().written.len(), 3);
}

#[test]
fn a_battery_report_is_kept_also_when_it_comes_unasked() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, LONG);
    link.connect();
    let state = board(&opener);
    assert_eq!(link.battery(), None);
    state
        .lock()
        .unwrap()
        .reports
        .push_back(vec![0x2a, 0x02, 0x80 | 64, 0]);
    link.poll();
    assert_eq!(
        link.battery(),
        Some(Battery {
            percent: 64,
            charging: true
        })
    );
    assert!(
        matches!(link.phase(), Phase::Connecting { .. }),
        "no position yet"
    );
    state.lock().unwrap().reports.push_back(a_report());
    state
        .lock()
        .unwrap()
        .reports
        .push_back(vec![0x2a, 0x02, 63, 0]);
    link.poll();
    assert_eq!(
        link.battery(),
        Some(Battery {
            percent: 63,
            charging: false
        })
    );
    link.disconnect();
    assert_eq!(link.battery(), None, "forgotten with the connection");
}

#[test]
fn a_failing_start_message_or_light_write_is_a_disconnect() {
    let role = Role::new("gadget");
    let (mut link, opener) = link(&role, LONG);
    link.connect();
    let state = board(&opener);
    state.lock().unwrap().fail_next_write = Some(Step::Write);
    link.poll(); // the first start message fails: the board is not usable
    assert_eq!(link.phase(), Phase::Disconnected);
    assert_eq!(role.get(), "gadget");

    link.connect();
    let state = board(&opener);
    state.lock().unwrap().reports.push_back(a_report());
    link.poll();
    assert!(link.write(&[0x0a, 0x08]));
    state.lock().unwrap().fail_next_write = Some(Step::Write);
    assert!(!link.write(&[0x0a, 0x08]));
    assert_eq!(link.phase(), Phase::Disconnected);
    assert_eq!(role.get(), "gadget");
    assert!(!link.write(&[1]), "no board, nothing written");
}

#[test]
fn a_pending_gadget_does_not_switch_the_port_back_during_a_connect_the_user_asked_for() {
    let path = std::env::temp_dir().join(format!("pc-role-pending-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir(&path).unwrap();
    let mut link = BoardLink::new(UsbRole::new(&path), Box::new(FakeOpener::new()), LONG, true);
    assert!(link.gadget_pending());
    fs::remove_dir(&path).unwrap();
    fs::write(&path, "x").unwrap();
    link.connect();
    assert_eq!(fs::read_to_string(&path).unwrap(), "host");
    assert!(!link.gadget_pending());
    std::thread::sleep(RETRY_GADGET + Duration::from_millis(50));
    link.poll();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "host",
        "no retry switched it back"
    );
    let _ = fs::remove_file(&path);
}
