//! Items built the way the host builds them — registered, then their first
//! `Get`s answered — through `Host`'s public API only: what the tests
//! run against, independent of the host's internals.

use crate::codec::reply::Reply;
use crate::tray::items::Item;
use crate::tray::items::host::Host;
use crate::tray::prop::Prop;
use crate::tray::prop_value::PropValue;
use crate::wire::call::Call;
use crate::wire::call::call_error::CallError;
use crate::wire::call::property::Property;
use crate::wire::messages::testing::FakeOutbox;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// A temporary /proc root; removed on drop, so a test that panics above
/// `host()` (an `unwrap()`, an assertion in the answer loop) still leaves
/// nothing behind — modelled on `host.rs`'s own `Proc` guard.
pub(crate) struct Proc(pub(crate) PathBuf);

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// How a fake item answers its first `Get`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answers {
    /// From its properties; any other property: UnknownProperty.
    Yes,
    /// Every `Get` times out (a silent application).
    Timeout,
    /// Never answered yet (not ready).
    Never,
}

pub(crate) struct Fake {
    props: Vec<(Prop, String)>,
    process: Option<String>,
    answers: Answers,
}

impl Fake {
    /// `Status` is parsed, `Menu` is a path, `ItemIsMenu` is "true" or not, the rest is text.
    pub(crate) fn new(props: &[(Prop, &str)]) -> Fake {
        Fake { props: props.iter().map(|(p, v)| (*p, v.to_string())).collect(), process: None, answers: Answers::Yes }
    }
    pub(crate) fn process(mut self, comm: &str) -> Fake {
        self.process = Some(comm.into());
        self
    }
    pub(crate) fn answers(mut self, a: Answers) -> Fake {
        self.answers = a;
        self
    }
}

fn value(p: Prop, v: &str) -> PropValue {
    match p {
        Prop::Status => PropValue::Status(alpheus_sources::session::tray::status::Status::parse(v)),
        Prop::Menu => PropValue::Path(v.into()),
        Prop::ItemIsMenu => PropValue::Bool(v == "true"),
        _ => PropValue::Text(v.into()),
    }
}

/// The fake at `name` (":1.100" is the first).
fn index(name: &str) -> Option<usize> {
    name.strip_prefix(":1.")?.parse::<usize>().ok()?.checked_sub(100)
}

fn answer(fakes: &[Fake], call: &Call) -> Option<Result<Reply, CallError>> {
    match call {
        Call::Get { destination, property: Property::Item(p), .. } => {
            let f = fakes.get(index(destination)?)?;
            match f.answers {
                Answers::Never => None,
                Answers::Timeout => Some(Err(CallError::Timeout)),
                Answers::Yes => Some(match f.props.iter().find(|(q, _)| q == p) {
                    Some((_, v)) => Ok(Reply::Prop(value(*p, v))),
                    None => Err(CallError::Remote("org.freedesktop.DBus.Error.UnknownProperty".into())),
                }),
            }
        }
        Call::GetConnectionUnixProcessID { name } => Some(Ok(Reply::Pid(1000 + index(name)? as u32))),
        _ => Some(Ok(Reply::Unit)),
    }
}

/// A host holding `fakes`, registered path-only by the unique names
/// ":1.100", ":1.101"… in order (pids 1000, 1001…, their `comm` in a
/// temporary proc root), every call answered as each fake says, until
/// nothing more is asked. The outbox comes back empty.
pub(crate) fn host(fakes: &[Fake]) -> (Host, FakeOutbox) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!("alpheus-{}-tray-proc-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _proc = Proc(root.clone());
    for (i, f) in fakes.iter().enumerate() {
        if let Some(comm) = &f.process {
            let dir = root.join((1000 + i).to_string());
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("comm"), format!("{comm}\n")).unwrap();
        }
    }
    // Our own unique name (never one of the fakes: they are registered as
    // ":1.100", ":1.101"…), as `Host::new` needs it.
    let mut host = Host::new(root.clone(), ":1.0".into());
    let mut out = FakeOutbox::default();
    for i in 0..fakes.len() {
        host.register("/StatusNotifierItem", &format!(":1.{}", 100 + i), &mut out);
    }
    loop {
        let calls = out.take();
        if calls.is_empty() {
            break;
        }
        for (id, call) in calls {
            if let Some(r) = answer(fakes, &call) {
                host.answer(id, r, &mut out);
            }
        }
    }
    out.sent.clear();
    (host, out)
    // `_proc` drops here, removing `root` whether we got here normally
    // or (were this not the last statement) by an earlier panic.
}

pub(crate) fn items(fakes: &[Fake]) -> Vec<Item> {
    host(fakes).0.items().to_vec()
}
