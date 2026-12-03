//! One owned action runner: bounded queue, one worker, panic-safe results.
pub mod service;

pub(crate) use service::ActionMsg;
pub use service::ActionService;
