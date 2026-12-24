//! Tests of the settings file's model: the round trip of a print and a parse, the whole write, the
//! pruning of an emptied table, a place for every key, and the write cap. No daemon, no clock.

mod class;
mod file;
mod saved;
mod support;
