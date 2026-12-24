//! A name to decode and what for.

use crate::features::wallpaper::job::purpose::Purpose;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    pub name: Box<str>,
    pub purpose: Purpose,
}
