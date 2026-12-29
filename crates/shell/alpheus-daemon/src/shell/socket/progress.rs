//! `Progress`, how far the read of a connection's request is.

use alpheus_ipc::launcher_ipc::request::Request;

#[derive(Debug)]
pub enum Progress {
    Pending,
    Ready(Request),
    Failed(String),
}
