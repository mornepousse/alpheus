//! `Progress`, how far the read of a connection's request is.

use alpheus_common::launcher_ipc::request::Request;

#[derive(Debug)]
pub enum Progress {
    Pending,
    Ready(Request),
    Failed(String),
}
