//! Quick-filter selection persisted for the Processes view.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcessQuickFilter {
    #[default]
    All,
    ActiveLoad,
    HighRam,
    EcoQos,
}

impl ProcessQuickFilter {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::All,
            1 => Self::ActiveLoad,
            2 => Self::HighRam,
            3 => Self::EcoQos,
            _ => Self::All,
        }
    }
    pub fn to_u8(self) -> u8 {
        match self {
            Self::All => 0,
            Self::ActiveLoad => 1,
            Self::HighRam => 2,
            Self::EcoQos => 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ProcessQuickFilter;

    #[test]
    fn quick_filter_roundtrip_and_fallback() {
        for f in [
            ProcessQuickFilter::All,
            ProcessQuickFilter::ActiveLoad,
            ProcessQuickFilter::HighRam,
            ProcessQuickFilter::EcoQos,
        ] {
            assert_eq!(ProcessQuickFilter::from_u8(f.to_u8()), f);
        }
        assert_eq!(ProcessQuickFilter::from_u8(99), ProcessQuickFilter::All);
    }
}
