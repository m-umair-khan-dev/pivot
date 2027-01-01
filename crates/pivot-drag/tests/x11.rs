// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! PV4-T03: `pivot-drag` on a real X server (Xvfb) with a private session
//! bus. A stand-in for Pivot's Shell1 door records what it is asked; the
//! drags, the buttons and Shift are made with XTEST, the way a person's
//! would reach the X server. Needs Xvfb (in Pivot's build image).

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use gio::prelude::*;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{self, ConnectionExt as _, CreateWindowAux, WindowClass};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

const BUS_NAME: &str = "io.github.m_umair_khan_dev.pivot";
const PATH: &str = "/io/github/m_umair_khan_dev/pivot";
const SHELL1_XML: &str = r#"<node>
  <interface name="io.github.m_umair_khan_dev.pivot.Shell1">
    <method name="ShowDropTarget">
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
    </method>
    <method name="HideDropTarget"/>
  </interface>
</node>"#;

struct Killed(Child);
impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(what: &str, timeout: Duration, mut ok: impl FnMut() -> bool) {
    let end = Instant::now() + timeout;
    while !ok() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A first line from a child's stdout: Xvfb's display, the bus address.
fn first_line(child: &mut Child) -> String {
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().expect("piped"))
        .read_line(&mut line)
        .expect("read");
    line.trim().to_owned()
}

fn xvfb() -> (Killed, String) {
    let mut child = Command::new("Xvfb")
        .args([
            "-displayfd",
            "1",
            "-nolisten",
            "tcp",
            "-screen",
            "0",
            "1280x800x24",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("Xvfb (in Pivot's build image) starts");
    let display = format!(":{}", first_line(&mut child));
    (Killed(child), display)
}

fn bus() -> (Killed, String) {
    let mut child = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address=1"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("dbus-daemon starts");
    let address = first_line(&mut child);
    (Killed(child), address)
}

/// Pivot's Shell1 door, recording "show X,Y" and "hide".
fn stand_in(address: String) -> Arc<Mutex<Vec<String>>> {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let seen = calls.clone();
    let (ready, is_ready) = mpsc::channel();
    std::thread::spawn(move || {
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                let connection = gio::DBusConnection::for_address_sync(
                    &address,
                    gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                        | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
                    None,
                    None::<&gio::Cancellable>,
                )
                .expect("the test bus");
                let node = gio::DBusNodeInfo::for_xml(SHELL1_XML).expect("valid XML");
                let interface = node
                    .lookup_interface("io.github.m_umair_khan_dev.pivot.Shell1")
                    .expect("interface");
                let _id = connection
                    .register_object(PATH, &interface)
                    .method_call(move |_, _, _, _, method, params, invocation| {
                        let call = match method {
                            "ShowDropTarget" => format!(
                                "show {},{}",
                                params.child_get::<i32>(0),
                                params.child_get::<i32>(1)
                            ),
                            other => other.to_owned(),
                        };
                        seen.lock().unwrap().push(call);
                        invocation.return_value(None);
                    })
                    .build()
                    .expect("registered");
                connection
                    .call_sync(
                        Some("org.freedesktop.DBus"),
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus",
                        "RequestName",
                        Some(&(BUS_NAME, 4u32).to_variant()),
                        None,
                        gio::DBusCallFlags::NONE,
                        5000,
                        None::<&gio::Cancellable>,
                    )
                    .expect("the name");
                ready.send(()).unwrap();
                glib::MainLoop::new(Some(&context), false).run();
            })
            .expect("thread default context");
    });
    is_ready
        .recv_timeout(Duration::from_secs(10))
        .expect("the stand-in is up");
    calls
}

struct Helper {
    _child: Killed,
    log: Arc<Mutex<String>>,
}

fn helper(display: &str, address: &str, config: &PathBuf) -> Helper {
    let mut child = Command::new(env!("CARGO_BIN_EXE_pivot-drag"))
        .env("DISPLAY", display)
        .env("DBUS_SESSION_BUS_ADDRESS", address)
        .env("PIVOT_DRAG_ANYWHERE", "1")
        .env("XDG_CONFIG_HOME", config)
        .env_remove("WAYLAND_DISPLAY")
        .stderr(Stdio::piped())
        .spawn()
        .expect("pivot-drag starts");
    let log = Arc::new(Mutex::new(String::new()));
    let mut stderr = child.stderr.take().unwrap();
    let sink = log.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 512];
        while let Ok(n) = stderr.read(&mut buf) {
            if n == 0 {
                break;
            }
            sink.lock()
                .unwrap()
                .push_str(&String::from_utf8_lossy(&buf[..n]));
        }
    });
    let helper = Helper {
        _child: Killed(child),
        log,
    };
    wait_for("pivot-drag to watch", Duration::from_secs(10), || {
        helper.log.lock().unwrap().contains("watching for drags")
    });
    helper
}

/// A person at the X server: the pointer, a button, Shift and a drag.
struct Person {
    conn: RustConnection,
    root: xproto::Window,
    window: xproto::Window,
    xdnd: xproto::Atom,
    shift: u8,
}

impl Person {
    fn new(display: &str) -> Self {
        let (conn, screen) = x11rb::connect(Some(display)).expect("X");
        let root = conn.setup().roots[screen].root;
        let window = conn.generate_id().unwrap();
        conn.create_window(
            0,
            window,
            root,
            0,
            0,
            10,
            10,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new(),
        )
        .unwrap();
        let xdnd = conn
            .intern_atom(false, b"XdndSelection")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
        let map = conn
            .get_keyboard_mapping(min, max - min + 1)
            .unwrap()
            .reply()
            .unwrap();
        let per = usize::from(map.keysyms_per_keycode);
        let shift = map
            .keysyms
            .chunks(per)
            .position(|syms| syms.contains(&0xffe1)) // Shift_L
            .map(|i| min + u8::try_from(i).unwrap())
            .expect("a Shift key");
        Person {
            conn,
            root,
            window,
            xdnd,
            shift,
        }
    }
    fn fake(&self, kind: u8, detail: u8, x: i16, y: i16) {
        self.conn
            .xtest_fake_input(kind, detail, x11rb::CURRENT_TIME, self.root, x, y, 0)
            .unwrap();
        self.conn.flush().unwrap();
    }
    fn move_to(&self, x: i16, y: i16) {
        self.fake(xproto::MOTION_NOTIFY_EVENT, 0, x, y);
    }
    fn button(&self, down: bool) {
        let kind = if down {
            xproto::BUTTON_PRESS_EVENT
        } else {
            xproto::BUTTON_RELEASE_EVENT
        };
        self.fake(kind, 1, 0, 0);
    }
    fn shift(&self, down: bool) {
        let kind = if down {
            xproto::KEY_PRESS_EVENT
        } else {
            xproto::KEY_RELEASE_EVENT
        };
        self.fake(kind, self.shift, 0, 0);
    }
    /// What a file manager does as a drag starts.
    fn start_drag(&self) {
        self.conn
            .set_selection_owner(self.window, self.xdnd, x11rb::CURRENT_TIME)
            .unwrap();
        self.conn.flush().unwrap();
    }
}

struct World {
    _x: Killed,
    _bus: Killed,
    calls: Arc<Mutex<Vec<String>>>,
    helper: Helper,
    person: Person,
    config: PathBuf,
}

fn world(name: &str) -> World {
    let config = std::env::temp_dir().join(format!("pivot-drag-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&config);
    std::fs::create_dir_all(config.join("pivot")).unwrap();
    let (x, display) = xvfb();
    let (bus_child, address) = bus();
    let calls = stand_in(address.clone());
    let helper = helper(&display, &address, &config);
    let person = Person::new(&display);
    World {
        _x: x,
        _bus: bus_child,
        calls,
        helper,
        person,
        config,
    }
}

impl World {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn wait_call(&self, call: &str) {
        wait_for(call, Duration::from_secs(10), || {
            self.calls().iter().any(|c| c == call)
        });
    }
}

#[test]
fn pv4_03_a_shift_tap_during_a_drag_opens_the_wheel_under_the_pointer() {
    let w = world("tap");
    w.person.move_to(300, 200);
    w.person.button(true);
    w.person.start_drag();
    w.person.move_to(320, 210);
    w.person.shift(true);
    std::thread::sleep(Duration::from_millis(120)); // a person's tap
    w.person.shift(false);
    w.wait_call("show 320,210");
    w.person.button(false);
    w.wait_call("HideDropTarget");
    assert_eq!(w.calls(), ["show 320,210", "HideDropTarget"]);
}

#[test]
fn pv4_03_shift_held_before_the_drag_opens_it_at_once() {
    let w = world("held");
    w.person.move_to(500, 400);
    w.person.shift(true);
    w.person.button(true);
    w.person.start_drag();
    w.wait_call("show 500,400");
    w.person.shift(false);
    w.person.button(false);
    w.wait_call("HideDropTarget");
    assert_eq!(w.calls(), ["show 500,400", "HideDropTarget"]);
}

#[test]
fn pv4_03_a_drag_without_shift_and_the_gesture_turned_off_do_nothing() {
    let w = world("off");
    // No Shift: the drag ends and nothing was asked.
    w.person.move_to(100, 100);
    w.person.button(true);
    w.person.start_drag();
    w.person.button(false);
    wait_for("the first drag to end", Duration::from_secs(10), || {
        w.helper.log.lock().unwrap().contains("the drag ended")
    });
    // Turned off in Pivot's settings: the helper says so and asks nothing.
    std::fs::write(
        w.config.join("pivot/settings.json"),
        r#"{"drag_gesture": false}"#,
    )
    .unwrap();
    w.person.shift(true);
    w.person.button(true);
    w.person.start_drag();
    wait_for(
        "the helper to see the gesture is off",
        Duration::from_secs(10),
        || w.helper.log.lock().unwrap().contains("the gesture is off"),
    );
    w.person.button(false);
    w.person.shift(false);
    assert!(w.calls().is_empty(), "{:?}", w.calls());
}
