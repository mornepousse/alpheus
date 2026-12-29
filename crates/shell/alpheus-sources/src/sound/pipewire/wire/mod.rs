//! The shapes `pw-dump -m` prints, as far as alpheus reads them.
//!
//! Every field not named here is
//! skipped, and a field of an unexpected type is absent, never a failed batch.

pub mod info;
pub mod lenient;
pub mod meta_entry;
pub mod meta_props;
pub mod node_props;
pub mod object;
pub mod params;
pub mod privacy;
pub mod profile_param;
pub mod props_param;
