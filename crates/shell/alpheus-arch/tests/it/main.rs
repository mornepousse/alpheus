//! The workspace checks: a crate depends only on layers below it, and no crate holds a symbolic
//! link. Each reads the workspace (`cargo metadata`, the file tree), never links it.

mod boundaries;
mod edges;
mod links;
mod source;
