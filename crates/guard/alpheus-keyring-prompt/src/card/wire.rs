//! `Wire`, the bus as the program uses it; a fake in the tests.

use crate::prompt::input::In;
use crate::prompt::out::Out;
use crate::wire::bus::Bus;

/// The bus as the program uses it; a fake in the tests.
pub trait Wire {
    fn read(&mut self) -> Vec<In>;
    fn write(&mut self, out: &[Out]);
}

impl Wire for Bus {
    fn read(&mut self) -> Vec<In> {
        Bus::read(self)
    }

    fn write(&mut self, out: &[Out]) {
        Bus::write(self, out);
    }
}
