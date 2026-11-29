//! Memory module translations for PULSE i18n.
//! **100% English Code** -- Ukrainian translations removed.

use super::{Key, Lang};

impl Lang {
    /// Translates a key for this language.
    /// This covers memory module keys and process table keys.
    /// Every key here is used by `memory/top_cards.rs` in release builds.
    pub(super) fn translate_memory(self, key: Key) -> Option<&'static str> {
        match (self, key) {
            // Memory module - Card headers
            (Lang::En, Key::PhysicalRamTitle) => Some("Physical Memory (RAM)"),
            (Lang::En, Key::SwapCommitTitle) => Some("Commit Charge & Kernel Pools"),

            // Memory module - Grid labels (Card 1: RAM)
            (Lang::En, Key::UsedTotal) => Some("Used / Total"),
            (Lang::En, Key::AvailableFree) => Some("Available RAM"),
            (Lang::En, Key::CachedStandby) => Some("OS Cache / Peak"),
            (Lang::En, Key::PeakSession) => Some("Peak"),

            // Memory module - Grid labels (Card 2: Swap/Commit)
            (Lang::En, Key::SwapUsedTotal) => Some("Pagefile Swap:"),
            (Lang::En, Key::CommitChargeLimit) => Some("Commit / Limit"),

            // Kernel mini-tiles
            (Lang::En, Key::KernelPool) => Some("Kernel Pools"),
            (Lang::En, Key::OsActivityTitle) => Some("OS Activity"),

            // Chart
            (Lang::En, Key::MemoryHistoryTitle) => Some("* MEMORY UTILIZATION HISTORY"),
            (Lang::En, Key::RamPercent) => Some("RAM %"),

            _ => None,
        }
    }
}
