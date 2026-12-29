//! `BootRead`, the two reads of the boot view.

use crate::diagnostics::analyze::Blame;
use alpheus_common::backends::result::BResult;

/// The slowest units and the critical chain, each as the worker read them.
pub type BootRead = (BResult<Vec<Blame>>, BResult<Vec<String>>);
