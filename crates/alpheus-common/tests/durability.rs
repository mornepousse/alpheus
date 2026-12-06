//! Durability: the rules that keep today's tree from describing yesterday. They read sources and
//! documents only: a comment of `crates/**` never cites a plan or narrates history (F1), every
//! `docs/…` or `crates/…` path a comment cites and every relative Markdown link exists (F2), and
//! every crate is named in AGENTS.md and ARCHITECTURE.md (F3). The comment scanner is the daemon's
//! (`support/code.rs`), reused through `#[path]`; a rule has its own module under `durability/`.

#[path = "../../alpheus-daemon/tests/support/code.rs"]
#[allow(dead_code)]
mod code;
#[path = "durability/comments.rs"]
mod comment_rules;
#[path = "durability/crates.rs"]
mod crate_rules;
#[path = "durability/helpers.rs"]
mod helpers;
#[path = "durability/paths.rs"]
mod path_rules;
