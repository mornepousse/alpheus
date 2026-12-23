//! Shield mode: the model, the worker and the USB listing (`alpheus-shield`, `shield/`), and the glue that runs its
//! commands and answers its verbs.

use alpheus_shield::shield as model;
#[cfg(test)]
pub(crate) use model::run;
pub(crate) use model::usb;
pub(crate) use model::{
    DevicesPlan, ERR_BUSY, ERR_NO_ALLOW, ERR_NOT_CONFIGURED, ERR_OFF, ERR_SAME, ERR_UNKNOWN, Edge, Finish, Job, NoticeKind, PICKER_PROMPT,
    Reason, RunOutcome, Shield, ShieldMail, ShieldView, VerbCtx, VerbPlan, device_name, devices_body, incoming, picked, picker,
    plan_allow_id, plan_devices, plan_verb, read_flag, spawn_job, status_text,
};

pub mod app;
#[cfg(test)]
pub(crate) use app::QuickOut;
pub(crate) use app::{Out, ShieldApp, Step};
