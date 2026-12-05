//! CPU process view mode and the persisted grouping toggle.

use crate::modules::cpu::table_state::CpuTableState;

/// CPU process view mode. `Clones` is the persisted default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CpuViewMode {
    Flat,
    #[default]
    Clones,
}

impl CpuTableState {
    /// Switches between Flat and Clones display modes.
    pub fn set_view_mode(&mut self, mode: CpuViewMode) {
        if self.view_mode == mode {
            return;
        }
        self.view_mode = mode;
        self.group_clones = mode == CpuViewMode::Clones;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_mode_tracks_clone_grouping() {
        let mut state = CpuTableState::default();
        state.set_view_mode(CpuViewMode::Flat);
        assert_eq!(state.view_mode, CpuViewMode::Flat);
        assert!(!state.group_clones);
        state.set_view_mode(CpuViewMode::Clones);
        assert_eq!(state.view_mode, CpuViewMode::Clones);
        assert!(state.group_clones);
    }
}
