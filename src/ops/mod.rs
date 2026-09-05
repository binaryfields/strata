pub use fault::{Failure, Fault};
pub use file::{create, rename};
pub use remove::{delete, trash};
pub use transfer::{copy, move_to, needs_copy, size};

mod fault;
mod file;
mod remove;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod sys;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
#[path = "sys_portable.rs"]
mod sys;
mod transfer;

pub type Step<'a> = &'a mut dyn FnMut(u64) -> Result<(), Fault>;
