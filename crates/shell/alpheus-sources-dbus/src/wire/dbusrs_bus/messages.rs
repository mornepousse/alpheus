//! The messages of the reading connection: a call built, a signal read, a method call refused.

use crate::wire::dbusrs_bus::method::Method;
use crate::wire::dbusrs_bus::replies::keys;
use crate::wire::dbusrs_bus::replies::path_string;
use crate::wire::dbusrs_bus::replies::sig;

use crate::machine::units;
use crate::wire::names::UPOWER;
use crate::wire::signal::Signal;
use dbus::Message;
use dbus::strings::{BusName, ErrorName, Interface, Path};
use std::io;

/// What `Signal::domain` needs from a received signal: its path, interface
/// and member, and the first string argument (the object path of an
/// `InterfacesAdded` or `InterfacesRemoved`) and the names of the few
/// members it reads. A body that doesn't parse gives nothing (the signal
/// counts). Changed values are never decoded.
pub fn signal(m: &Message) -> Signal {
    let member = m.member().map(|x| x.to_string()).unwrap_or_default();
    let mut it = m.iter_init();
    let (arg0, names) = match member.as_str() {
        "NameOwnerChanged" => (it.get::<&str>().map(String::from), Vec::new()),
        "PropertiesChanged" if sig(&mut it).as_deref() == Some("s") => {
            let interface = it.get::<&str>().map(String::from);
            it.next();
            if sig(&mut it).as_deref() != Some("a{sv}") {
                (None, Vec::new())
            } else {
                let mut names = keys(&mut it);
                it.next();
                names.extend(it.get::<Vec<String>>().unwrap_or_default());
                (interface, names)
            }
        }
        "InterfacesAdded" if sig(&mut it).as_deref() == Some("o") => {
            let at = it.get::<Path>().map(path_string);
            it.next();
            (at, if sig(&mut it).as_deref() == Some("a{sa{sv}}") { keys(&mut it) } else { Vec::new() })
        }
        "InterfacesRemoved" => match m.read2::<Path, Vec<String>>() {
            Ok((p, names)) => (Some(path_string(p)), names),
            Err(_) => (None, Vec::new()),
        },
        // logind's bool argument, kept as "true"/"false": `Signal::is_wake` reads it.
        "PrepareForSleep" => (it.get::<bool>().map(|b| b.to_string()), Vec::new()),
        _ => (None, Vec::new()),
    };
    Signal {
        path: m.path().map(|p| p.to_string()).unwrap_or_default(),
        interface: m.interface().map(|i| i.to_string()).unwrap_or_default(),
        member,
        arg0,
        names,
    }
}

/// Whether a signal was broadcast, as every signal of a service the rules name is. One with a
/// destination (a unicast to the bar's unique name) is delivered whatever the match rules say, and
/// the bus's default policy lets any local user send one: it is dropped here, never read.
pub(super) fn broadcast(m: &Message) -> bool {
    m.destination().is_none()
}

/// The message of a call, never allowed to auto-start its destination: a
/// second lock on D-Bus activation, besides calling unique names only.
/// `Message::new_method_call` takes its arguments through `Into<BusName>` /
/// `Into<Path>` / `Into<Interface>`, whose `&str` impl *unwraps* (dbus-rs
/// 0.9.12, `strings.rs`): validating here first turns a malformed
/// `destination` or `path` into an `io::Error`, never a panic of the D-Bus
/// thread.
pub fn message(destination: &str, path: &str, m: Method, arg: Option<&str>) -> io::Result<Message> {
    let at_manager = path == units::PATH;
    let destination = BusName::new(destination).map_err(io::Error::other)?;
    let path = Path::new(path).map_err(io::Error::other)?;
    let interface = Interface::new(m.interface()).map_err(io::Error::other)?;
    let mut msg = Message::new_method_call(destination, path, interface, m.name()).map_err(io::Error::other)?;
    msg.set_auto_start(false);
    Ok(match (m, arg) {
        // One property of one object: systemd's failed-units count (the interface argument is
        // the Manager's, fixed here), never any other, never `GetAll`.
        (Method::Get, Some(p)) if p == units::PROPERTY && at_manager => msg.append2(units::MANAGER, p),
        (Method::Get, _) => return Err(io::Error::other("Get: systemd's NFailedUnits only")),
        (Method::Subscribe, None) if at_manager => msg,
        (Method::Subscribe, _) => return Err(io::Error::other("Subscribe: systemd's Manager only")),
        // Flags 0; UPower is the only service this call may name.
        (Method::StartServiceByName, Some(a)) if a == UPOWER => msg.append2(a, 0u32),
        (Method::StartServiceByName, _) => return Err(io::Error::other("StartServiceByName: UPower only")),
        (_, Some(a)) => msg.append1(a),
        (_, None) => msg,
    })
}

/// The answer to a method call addressed to the bar: nobody may call it.
pub fn refusal(call: &Message) -> Message {
    let name = ErrorName::from("org.freedesktop.DBus.Error.UnknownMethod");
    call.error(&name, c"the bar answers no call")
}
