//! Roblox clients UnknownALT started: the multi-instance lock, process tracking, log watching
//! and closing. Idle reminders (`afk`) use tracked session state.

pub mod afk;
pub(crate) mod audio;
mod autopsy;
pub(crate) mod capture;
pub mod gpu;
pub mod limits;
pub mod logwatch;
pub mod metrics;
pub mod multi;
pub mod process;
pub mod qos;
pub mod resize;
pub mod thumbs;
pub mod window;
mod tracker;

pub mod rejoin;
pub mod reasons;
pub mod client_windows;
pub use tracker::{LOG_SKEW_SECS, Tracker, Transition, auth_failed, challenged, closed, SPOTS_KEY, frame_size, hung, layout_area, layout_batch_done, unexpected, wrong_account};
