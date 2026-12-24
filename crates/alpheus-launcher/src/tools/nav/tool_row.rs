//! `ToolRow`, a row of the Tools list.

use crate::tools::nav::row_id::RowId;
use crate::tools::nav::trail::Trail;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRow {
    pub id: RowId,
    pub icon: Option<char>,
    pub text: String,
    pub trail: Trail,
}
