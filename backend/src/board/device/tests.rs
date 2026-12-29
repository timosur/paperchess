use super::*;
use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

struct Tree(PathBuf);

impl Tree {
    fn new() -> Tree {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("pc-usb-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sys")).unwrap();
        fs::create_dir_all(root.join("dev")).unwrap();
        Tree(root)
    }

    fn paths(&self) -> UsbPaths {
        UsbPaths {
            sysfs: self.0.join("sys"),
            devfs: self.0.join("dev"),
        }
    }

    /// A sysfs entry for a device, and (when `node`) its device file.
    fn device(&self, name: &str, vendor: &str, product: &str, bus: u32, dev: u32, node: bool) {
        let dir = self.0.join("sys").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("idVendor"), format!("{vendor}\n")).unwrap();
        fs::write(dir.join("idProduct"), format!("{product}\n")).unwrap();
        fs::write(dir.join("busnum"), format!("{bus}\n")).unwrap();
        fs::write(dir.join("devnum"), format!("{dev}\n")).unwrap();
        if node {
            let bus_dir = self.0.join("dev").join(format!("{bus:03}"));
            fs::create_dir_all(&bus_dir).unwrap();
            fs::write(bus_dir.join(format!("{dev:03}")), b"").unwrap();
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---- lookup over a fake tree ----

#[test]
fn the_board_is_found_by_its_ids_in_a_fake_tree() {
    let t = Tree::new();
    t.device("1-1", "1d6b", "0002", 1, 1, true); // a hub
    t.device("1-2", "2d80", "8002", 1, 7, true); // the board
    t.device("2-1", "046d", "c52b", 2, 3, true);
    // An interface directory has no ids and is skipped.
    fs::create_dir_all(t.0.join("sys/1-2:1.0")).unwrap();
    assert_eq!(find_device(&t.paths()).unwrap(), t.0.join("dev/001/007"));
}

#[test]
fn the_lookup_reads_bus_and_device_numbers_in_decimal_with_three_digits() {
    let t = Tree::new();
    t.device("3-14", "2d80", "8002", 3, 14, true);
    assert_eq!(find_device(&t.paths()).unwrap(), t.0.join("dev/003/014"));
}

#[test]
fn no_board_is_a_lookup_error() {
    let t = Tree::new();
    t.device("1-1", "1d6b", "0002", 1, 1, true);
    t.device("1-3", "2d80", "8001", 1, 5, true); // right vendor, other product
    assert_eq!(find_device(&t.paths()).unwrap_err().step, Step::Lookup);
    // An empty tree, and a missing sysfs.
    let empty = Tree::new();
    assert_eq!(find_device(&empty.paths()).unwrap_err().step, Step::Lookup);
    let missing = UsbPaths {
        sysfs: empty.0.join("nowhere"),
        devfs: empty.0.join("dev"),
    };
    assert_eq!(find_device(&missing).unwrap_err().step, Step::Lookup);
}

#[test]
fn a_board_whose_device_file_is_missing_is_not_found() {
    let t = Tree::new();
    t.device("1-2", "2d80", "8002", 1, 7, false);
    assert_eq!(find_device(&t.paths()).unwrap_err().step, Step::Lookup);
}

#[test]
fn damaged_sysfs_entries_are_skipped_not_fatal() {
    let t = Tree::new();
    let dir = t.0.join("sys/1-1");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("idVendor"), "2d80\n").unwrap();
    fs::write(dir.join("idProduct"), "8002\n").unwrap();
    fs::write(dir.join("busnum"), "not a number\n").unwrap();
    fs::write(dir.join("devnum"), "\n").unwrap();
    t.device("1-2", "2d80", "8002", 1, 9, true);
    assert_eq!(find_device(&t.paths()).unwrap(), t.0.join("dev/001/009"));
}

// ---- the structures and numbers of the 32-bit tablet ----

#[test]
fn the_ioctl_numbers_are_the_probes_on_32_bit() {
    // The numbers of `linux/usbdevice_fs.h` on 32-bit ARM (and i386: strace shows 0x802c550a).
    assert_eq!(CLAIMINTERFACE, 0x8004550F);
    assert_eq!(RELEASEINTERFACE, 0x80045510);
    assert_eq!(DISCONNECT_CODE, 0x5516);
    assert_eq!(CONNECT_CODE, 0x5517);
    if std::mem::size_of::<usize>() == 4 {
        assert_eq!(IOCTL, 0xC00C5512);
        assert_eq!(SUBMITURB, 0x802C550A);
        assert_eq!(REAPURBNDELAY, 0x4004550D);
    } else {
        // The 64-bit layout, for a development machine: pointers are twice as big.
        assert_eq!(IOCTL, 0xC0105512);
        assert_eq!(SUBMITURB, 0x8038550A);
        assert_eq!(REAPURBNDELAY, 0x4008550D);
    }
}

// ---- the usbfs layer against a kernel that is played by a closure ----

/// What the pretend kernel saw, and what it will answer.
#[derive(Default)]
struct Kernel {
    /// Requests in order, by name.
    calls: Vec<&'static str>,
    /// The URBs that are submitted and not yet completed (their addresses).
    submitted: Vec<*mut Urb>,
    /// URBs that completed, to be reaped, with the bytes an in-URB delivers.
    completed: Vec<(*mut Urb, Vec<u8>, c_int)>,
    /// The request that fails, and with which errno.
    fail: Option<(&'static str, i32)>,
    /// The bytes of every out-URB.
    out_bytes: Vec<Vec<u8>>,
}

fn name_of(request: c_ulong) -> &'static str {
    match request {
        IOCTL => "ioctl",
        CLAIMINTERFACE => "claim",
        RELEASEINTERFACE => "release",
        SUBMITURB => "submit",
        REAPURBNDELAY => "reap",
        DISCARDURB => "discard",
        _ => "other",
    }
}

fn play_kernel(kernel: Rc<RefCell<Kernel>>) -> SysCall {
    Box::new(move |_fd, request, argument| {
        let mut k = kernel.borrow_mut();
        let mut name = name_of(request);
        if request == IOCTL {
            // SAFETY: the layer passes a valid `IoctlRequest` for this request.
            let code = unsafe { (*(argument as *const IoctlRequest)).code };
            name = if code == DISCONNECT_CODE {
                "detach"
            } else {
                "attach"
            };
        }
        k.calls.push(name);
        if let Some((failing, errno)) = k.fail {
            if failing == name {
                return Err(io::Error::from_raw_os_error(errno));
            }
        }
        match request {
            SUBMITURB => {
                let urb = argument as *mut Urb;
                // SAFETY: the layer passes a valid `Urb`.
                let (endpoint, length, buffer) = unsafe {
                    (
                        (*urb).endpoint,
                        (*urb).buffer_length,
                        (*urb).buffer as *const u8,
                    )
                };
                if endpoint == ENDPOINT_OUT {
                    // SAFETY: the buffer holds `length` bytes.
                    let bytes = unsafe { std::slice::from_raw_parts(buffer, length as usize) };
                    k.out_bytes.push(bytes.to_vec());
                    k.completed.push((urb, Vec::new(), 0));
                } else {
                    k.submitted.push(urb);
                }
                Ok(())
            }
            REAPURBNDELAY => {
                if k.completed.is_empty() {
                    return Err(io::Error::from_raw_os_error(libc::EAGAIN));
                }
                let (urb, bytes, status) = k.completed.remove(0);
                // SAFETY: `urb` is a URB the layer submitted and still owns; its buffer has
                // room for a packet; `argument` is the `*mut *mut` the layer gave.
                unsafe {
                    (*urb).status = status;
                    (*urb).actual_length = bytes.len() as c_int;
                    std::ptr::copy_nonoverlapping(
                        bytes.as_ptr(),
                        (*urb).buffer as *mut u8,
                        bytes.len(),
                    );
                    *(argument as *mut *mut Urb) = urb;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    })
}

impl Kernel {
    /// The board sends `bytes` on the in endpoint.
    fn deliver(&mut self, bytes: &[u8], status: c_int) {
        let urb = self.submitted.remove(0);
        self.completed.push((urb, bytes.to_vec(), status));
    }
}

fn open_on(kernel: &Rc<RefCell<Kernel>>) -> Result<UsbfsDevice, DeviceError> {
    let t = Tree::new();
    t.device("1-2", "2d80", "8002", 1, 7, true);
    UsbfsDevice::open_with(&t.paths(), play_kernel(kernel.clone()))
}

#[test]
fn opening_detaches_claims_and_starts_reading_in_that_order() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let device = open_on(&kernel).unwrap();
    assert_eq!(kernel.borrow().calls, ["detach", "claim", "submit"]);
    assert!(device.poll_fd().is_some());
}

#[test]
fn reports_are_reaped_without_waiting_and_reading_goes_on() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    // Nothing yet: `None` at once.
    assert_eq!(device.read_report().unwrap(), None);
    let report = crate::board::position::encode_report(
        &crate::board::position::board_from_placement("8/8/8/8/8/8/8/K6k").unwrap(),
    );
    kernel.borrow_mut().deliver(&report, 0);
    assert_eq!(device.read_report().unwrap().as_deref(), Some(&report[..]));
    // The in-URB was submitted again: another report can arrive.
    kernel.borrow_mut().deliver(&[0x2a, 0x02, 80, 0], 0);
    assert_eq!(
        device.read_report().unwrap().as_deref(),
        Some(&[0x2a, 0x02, 80, 0][..])
    );
    assert_eq!(device.read_report().unwrap(), None);
}

#[test]
fn writes_are_urbs_on_the_out_endpoint_and_are_reaped() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    device.write(&[0x21, 0x01, 0x00]).unwrap();
    device
        .write(&[0x0a, 0x08, 0, 0, 0, 0, 0, 0, 0x80, 0])
        .unwrap();
    assert_eq!(
        kernel.borrow().out_bytes,
        [
            vec![0x21, 0x01, 0x00],
            vec![0x0a, 0x08, 0, 0, 0, 0, 0, 0, 0x80, 0]
        ]
    );
    assert_eq!(device.writing.len(), 2);
    // Both completed: reaping takes them off the list.
    assert_eq!(device.read_report().unwrap(), None);
    assert!(device.writing.is_empty());
}

#[test]
fn a_write_that_does_not_fit_or_piles_up_is_refused() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    assert_eq!(device.write(&[]).unwrap_err().step, Step::Write);
    assert_eq!(device.write(&[0u8; 65]).unwrap_err().step, Step::Write);
    for _ in 0..MAX_PENDING_WRITES {
        device.write(&[1]).unwrap();
    }
    assert_eq!(device.write(&[1]).unwrap_err().step, Step::Write);
}

// Spec scenario "Device errors map to disconnect" (the mapping half, each failing step)
#[test]
fn every_failing_step_is_a_typed_error() {
    for (failing, step, errno) in [
        ("detach", Step::Detach, libc::EPERM),
        ("claim", Step::Claim, libc::EBUSY),
        ("submit", Step::Submit, libc::ENODEV),
    ] {
        let kernel = Rc::new(RefCell::new(Kernel {
            fail: Some((failing, errno)),
            ..Kernel::default()
        }));
        let error = open_on(&kernel).err().expect(failing);
        assert_eq!(error.step, step, "{failing}");
        assert_eq!(error.source.unwrap().raw_os_error(), Some(errno));
        // What was done is undone: the interface is released and the driver reattached.
        let calls = kernel.borrow().calls.clone();
        assert_eq!(calls.last(), Some(&"attach"), "{failing}: {calls:?}");
    }
}

#[test]
fn the_lookup_and_open_steps_fail_with_their_own_step() {
    let t = Tree::new();
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    // Lookup: nothing in the tree.
    let e = UsbfsDevice::open_with(&t.paths(), play_kernel(kernel.clone()))
        .err()
        .unwrap();
    assert_eq!(e.step, Step::Lookup);
    // Open: the device file is a directory.
    t.device("1-2", "2d80", "8002", 1, 7, false);
    fs::create_dir_all(t.0.join("dev/001/007")).unwrap();
    let e = UsbfsDevice::open_with(&t.paths(), play_kernel(kernel.clone()))
        .err()
        .unwrap();
    assert_eq!(e.step, Step::Open);
    assert!(kernel.borrow().calls.is_empty());
}

#[test]
fn no_kernel_driver_to_detach_is_fine() {
    let kernel = Rc::new(RefCell::new(Kernel {
        fail: Some(("detach", libc::ENODATA)),
        ..Kernel::default()
    }));
    assert!(open_on(&kernel).is_ok());
}

#[test]
fn a_read_that_fails_or_a_transfer_that_ends_in_an_error_is_a_reap_error() {
    // The system call itself fails (unplugged).
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    kernel.borrow_mut().fail = Some(("reap", libc::ENODEV));
    assert_eq!(device.read_report().unwrap_err().step, Step::Reap);
    // The transfer completes with an error status.
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    kernel.borrow_mut().deliver(&[], -libc::ENODEV);
    let e = device.read_report().unwrap_err();
    assert_eq!(e.step, Step::Reap);
    assert_eq!(e.source.unwrap().raw_os_error(), Some(libc::ENODEV));
    // Resubmitting fails.
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    kernel.borrow_mut().deliver(&[1, 2, 3], 0);
    kernel.borrow_mut().fail = Some(("submit", libc::ENODEV));
    assert_eq!(device.read_report().unwrap_err().step, Step::Submit);
}

#[test]
fn a_failed_write_submit_or_completion_is_an_error() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    kernel.borrow_mut().fail = Some(("submit", libc::EPIPE));
    assert_eq!(device.write(&[1, 2]).unwrap_err().step, Step::Submit);
    kernel.borrow_mut().fail = None;
    device.write(&[1, 2]).unwrap();
    let urb = kernel.borrow().completed[0].0;
    kernel.borrow_mut().completed[0] = (urb, Vec::new(), -libc::ESHUTDOWN);
    assert_eq!(device.read_report().unwrap_err().step, Step::Reap);
}

#[test]
fn a_transfer_the_layer_never_submitted_is_an_error_not_a_crash() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    let mut stranger = Box::new(unsafe { std::mem::zeroed::<Urb>() });
    let address: *mut Urb = &mut *stranger;
    kernel.borrow_mut().completed.push((address, Vec::new(), 0));
    // The pretend kernel copies zero bytes into the stranger's null buffer: skip that for it.
    stranger.buffer = [0u8; 8].to_vec().leak().as_mut_ptr().cast();
    assert_eq!(device.read_report().unwrap_err().step, Step::Reap);
}

#[test]
fn closing_discards_releases_and_reattaches_and_is_done_once() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    device.write(&[1]).unwrap();
    kernel.borrow_mut().calls.clear();
    device.close();
    assert_eq!(
        kernel.borrow().calls,
        ["discard", "discard", "release", "attach"],
        "the in-URB and the write are taken back, then release, then usbhid is reattached"
    );
    assert!(device.poll_fd().is_none());
    device.close();
    drop(device);
    assert_eq!(
        kernel.borrow().calls.len(),
        4,
        "a second close does nothing"
    );
}

#[test]
fn dropping_the_device_closes_it() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let device = open_on(&kernel).unwrap();
    drop(device);
    let calls = kernel.borrow().calls.clone();
    assert_eq!(&calls[calls.len() - 2..], ["release", "attach"]);
}

#[test]
fn close_survives_every_step_failing() {
    let kernel = Rc::new(RefCell::new(Kernel::default()));
    let mut device = open_on(&kernel).unwrap();
    kernel.borrow_mut().fail = Some(("release", libc::ENODEV));
    device.close();
    assert!(
        kernel.borrow().calls.contains(&"attach"),
        "reattach is tried anyway"
    );
}

// ---- the fake device ----

#[test]
fn the_fake_device_plays_reports_and_records_writes() {
    let (mut device, state) = FakeDevice::new();
    state.lock().unwrap().reports.push_back(vec![1, 2, 3]);
    assert_eq!(device.read_report().unwrap(), Some(vec![1, 2, 3]));
    assert_eq!(device.read_report().unwrap(), None);
    device.write(&[9, 9]).unwrap();
    assert_eq!(state.lock().unwrap().written, [vec![9, 9]]);
    state.lock().unwrap().fail_next_read = Some(Step::Reap);
    assert_eq!(device.read_report().unwrap_err().step, Step::Reap);
    device.close();
    assert!(state.lock().unwrap().closed);
    assert!(device.write(&[1]).is_err());
}

#[test]
fn the_fake_opener_hands_out_devices_in_turn() {
    let mut opener = FakeOpener::new();
    assert_eq!(opener.open().err().unwrap().step, Step::Lookup);
    opener.devices.push_back(FakeDevice::new().0);
    opener.present = false;
    assert!(opener.open().is_err());
    opener.present = true;
    assert!(opener.open().is_ok());
    assert_eq!(opener.opened, 1);
}

// ---- the board played from a file ----

#[test]
fn a_file_board_reads_whole_lines_in_order_and_records_writes() {
    let t = Tree::new();
    let path = t.0.join("board.in");
    let mut opener = FileOpener::new(&path);
    assert_eq!(
        opener.open().err().unwrap().step,
        Step::Lookup,
        "no file, no board"
    );
    fs::write(&path, "0102\nzz\n").unwrap();
    let mut device = opener.open().unwrap();
    assert_eq!(device.read_report().unwrap(), Some(vec![1, 2]));
    assert_eq!(
        device.read_report().unwrap(),
        Some(vec![]),
        "not hex: an empty report"
    );
    assert_eq!(device.read_report().unwrap(), None);
    // A line that is not finished yet is not read.
    fs::write(&path, "0102\nzz\n0304").unwrap();
    assert_eq!(device.read_report().unwrap(), None);
    fs::write(&path, "0102\nzz\n0304\nERR\n").unwrap();
    assert_eq!(device.read_report().unwrap(), Some(vec![3, 4]));
    assert_eq!(device.read_report().unwrap_err().step, Step::Reap);
    device.write(&[0x0a, 0x08]).unwrap();
    device.write(&[0x21]).unwrap();
    assert_eq!(
        fs::read_to_string(t.0.join("board.in.out")).unwrap(),
        "0a08\n21\n"
    );
    // A new connection goes on where the old one stopped.
    device.close();
    assert!(device.write(&[1]).is_err());
    let mut again = opener.open().unwrap();
    assert_eq!(again.read_report().unwrap(), None);
}
