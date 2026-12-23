//! The judge's checks (the harness design, agent-rules §3.3,
//! split-in-place §a.4). Each reads the workspace as text or as `cargo metadata`, never links it,
//! and each has a canary: a synthetic input it must flag.

mod docs;
mod edges;
mod family;
mod goldens;
mod guards;
mod keep;
mod links;
mod map;
mod reach;
mod reexports;
mod rules;
mod source;
mod test_folders;
mod tidy;
mod tripwires;
mod vocab;
