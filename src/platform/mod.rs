//! Platform abstraction layer for PULSE Win32 helpers.
//! Strictly zero egui imports; localized unsafe blocks only.

pub mod actions;
#[cfg(test)]
mod actions_tests;
pub mod deep_clean;
#[cfg(target_os = "windows")]
mod deep_clean_win;
pub mod dxgi_gpu;
#[cfg(any(target_os = "windows", test))]
mod eco_priority;
pub mod file_lock;
pub mod handle;
#[cfg(test)]
mod handle_tests;
pub mod hotkey;
mod hybrid_core_detect;
pub mod hybrid_cores;
pub mod instance;
pub mod locale;
pub mod location;
pub mod pdh_gpu;
mod pdh_gpu_ai;
pub mod pdh_gpu_counters;
#[cfg(target_os = "windows")]
mod pdh_wide;
pub mod pick_window;
pub mod process_error;
pub mod protected;
pub mod qos;
pub mod services_startup;
pub mod suspend;
#[cfg(any(target_os = "windows", test))]
mod suspend_identity;
#[cfg(test)]
mod suspend_tests;
pub mod sys_metrics;
pub mod target;
pub mod tray;
pub mod trim;
pub mod win32_api;
pub mod win32_cpu;

// No blanket re-exports (B20-B-09). Use concrete submodules.
