//! Reading `pw-dump -m`'s output array by array into the model.

use super::frame::Arrays;
use super::*;

/// Reads `pw-dump -m` until its output ends, with nobody to open a panel (`Scope::Bar` or
/// `Scope::Osd` throughout).
pub fn follow(output: impl Read, scope: Scope, publish: &mut dyn FnMut(SoundState) -> bool) -> io::Result<()> {
    follow_tapped(output, scope, &SoundTap::default(), publish)
}

/// Reads `pw-dump -m` until its output ends. Each array is cut from the stream into one reused
/// buffer (`Arrays`) and parsed on its own from that slice, without the lock; then, under it, applied to the tap's model and compared
/// with the last state published under the scope in effect (`base`, or `Scope::Panel` while the
/// panel is open). A new stream starts from a new model and keeps the panel's flag; the model goes
/// when the stream does (`Forget`).
pub fn follow_tapped(output: impl Read, base: Scope, tap: &SoundTap, publish: &mut dyn FnMut(SoundState) -> bool) -> io::Result<()> {
    let privacy = {
        let mut t = tap.lock();
        t.model = Model::new(t.privacy);
        t.last = None;
        t.privacy
    };
    let _forget = Forget(tap);
    // Without the module the lean `Object` is parsed: nothing more.
    if privacy {
        follow_batches::<PrivacyObject>(output, base, tap, publish, Model::apply_privacy)
    } else {
        follow_batches::<Object>(output, base, tap, publish, Model::apply)
    }
}

fn follow_batches<T: serde::de::DeserializeOwned>(
    output: impl Read,
    base: Scope,
    tap: &SoundTap,
    publish: &mut dyn FnMut(SoundState) -> bool,
    apply: fn(&mut Model, Vec<T>),
) -> io::Result<()> {
    let invalid = |e: &dyn std::fmt::Display| io::Error::new(io::ErrorKind::InvalidData, format!("pw-dump: {e}"));
    let mut arrays = Arrays::new(io::BufReader::new(output));
    while let Some(array) = arrays.next_array().map_err(|e| invalid(&e))? {
        let batch = serde_json::from_slice::<Vec<T>>(array).map_err(|e| invalid(&e))?;
        let state = {
            let mut t = tap.lock();
            let Tapped { model, panel, last, .. } = &mut *t;
            apply(model, batch);
            let scope = if *panel { Scope::Panel } else { base };
            if last.as_ref().is_some_and(|l| model.matches(l, scope)) {
                continue;
            }
            let s = model.state_in(scope);
            *last = Some(s.clone());
            s
        };
        if !publish(state) {
            return Ok(());
        }
    }
    Err(io::Error::new(io::ErrorKind::UnexpectedEof, "pw-dump: end of output"))
}

#[cfg(test)]
mod benchmark {
    use super::*;
    use std::time::Instant;

    /// A dump the size of a workstation's first array (about 600 KB), parsed the old way (a
    /// reader, one byte at a time) and the new (the framed array, from a slice). Prints the times.
    #[test]
    #[ignore = "benchmark"]
    fn parsing_a_whole_graph_from_a_reader_or_from_a_slice() {
        let one = include_str!("../../../tests/fixtures/pw-dump-initial.json").trim();
        let body = &one[1..one.len() - 1];
        let text = format!("[{}]", vec![body; 65].join(","));
        let (rounds, mut old, mut new) = (20, Vec::new(), Vec::new());
        for _ in 0..rounds {
            let t = Instant::now();
            let n = serde_json::Deserializer::from_reader(io::BufReader::new(text.as_bytes())).into_iter::<Vec<Object>>().count();
            old.push(t.elapsed());
            let t = Instant::now();
            let mut arrays = Arrays::new(io::BufReader::new(text.as_bytes()));
            let array = arrays.next_array().unwrap().unwrap();
            let batch = serde_json::from_slice::<Vec<Object>>(array).unwrap();
            new.push(t.elapsed());
            assert!(n == 1 && batch.len() > 100);
        }
        old.sort();
        new.sort();
        println!(
            "{} KB: reader median {:?} (min {:?}), slice median {:?} (min {:?})",
            text.len() / 1000,
            old[rounds / 2],
            old[0],
            new[rounds / 2],
            new[0]
        );
    }
}
