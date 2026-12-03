//! One owned action runner: bounded queue, one worker, panic-safe results.
pub mod model;
pub mod ops;
pub mod service;

pub(crate) use service::ActionMsg;
pub use service::{ActionService, SubmitError};

#[cfg(test)]
#[path = "model_tests.rs"]
mod model_tests;
#[cfg(test)]
#[path = "ops_tests.rs"]
mod ops_tests;
