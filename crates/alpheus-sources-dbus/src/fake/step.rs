//! `Step`, a signal the fake bus plays and what it changes first.

use crate::fake::fake_bus::FakeBus;

use crate::wire::signal::Signal;

/// A step of a scripted session: the signal, and what changes on the bus
/// just before it is received.
pub type Step = (Signal, fn(&mut FakeBus));

pub fn signal(path: &str, interface: &str, member: &str, arg0: Option<&str>) -> Signal {
    Signal { path: path.into(), interface: interface.into(), member: member.into(), arg0: arg0.map(String::from), names: Vec::new() }
}

/// The same signal, carrying property names (PropertiesChanged) or
/// interfaces (InterfacesAdded, InterfacesRemoved).
pub fn with_names(mut s: Signal, names: &[&str]) -> Signal {
    s.names = names.iter().map(|n| n.to_string()).collect();
    s
}
