//! `Arm`, the function that arms the clock's source for a period.

use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};

/// What arms the clock's source for a period (`seconds`): None when the loop refused it.
pub type Arm<D> = fn(&LoopHandle<'static, D>, bool) -> Option<RegistrationToken>;
