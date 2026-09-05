pub use fault::{Failure, Fault};
pub use file::{create, rename};
pub use remove::{delete, trash};
pub use transfer::{copy, move_to, needs_copy, size};

mod fault;
mod file;
mod remove;
mod transfer;

pub type Step<'a> = &'a mut dyn FnMut(u64) -> Result<(), Fault>;
