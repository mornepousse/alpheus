//! The launcher socket's limits: how long a request and a reply may take, how many connections are read at once.

use std::time::Duration;

pub const REQUEST_DEADLINE: Duration = Duration::from_secs(2);
pub const REPLY_TIMEOUT: Duration = Duration::from_millis(200);
pub const MAX_CONNECTIONS: usize = 8;
