//! `Shown`, what the field draws of its answer.

pub enum Shown<'a> {
    Dots(usize),
    Text(&'a str),
}
