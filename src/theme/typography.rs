//! Typography roles from DESIGN.md. Weights are mapped to the bundled Regular
//! faces until static Medium/SemiBold TTFs are added to `assets/fonts`.

use eframe::egui::{FontFamily, FontId};

/// The eleven typography roles of the Obsidian Cyan Cockpit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    HeadlineLg,
    HeadlineMd,
    HeadlineSm,
    BodyLg,
    BodyMd,
    BodySm,
    TelemetryDisplay,
    TelemetryValue,
    TelemetryUnit,
    LabelMd,
    LabelSm,
}

impl TextRole {
    /// Every role, useful for token tests and future theme editors.
    pub const ALL: [TextRole; 11] = [
        TextRole::HeadlineLg,
        TextRole::HeadlineMd,
        TextRole::HeadlineSm,
        TextRole::BodyLg,
        TextRole::BodyMd,
        TextRole::BodySm,
        TextRole::TelemetryDisplay,
        TextRole::TelemetryValue,
        TextRole::TelemetryUnit,
        TextRole::LabelMd,
        TextRole::LabelSm,
    ];

    /// Design font size in points.
    pub const fn size(self) -> f32 {
        match self {
            TextRole::HeadlineLg => 24.0,
            TextRole::HeadlineMd => 18.0,
            TextRole::HeadlineSm => 14.0,
            TextRole::BodyLg => 14.0,
            TextRole::BodyMd => 13.0,
            TextRole::BodySm => 12.0,
            TextRole::TelemetryDisplay => 20.0,
            TextRole::TelemetryValue => 13.0,
            TextRole::TelemetryUnit => 11.0,
            TextRole::LabelMd => 12.0,
            TextRole::LabelSm => 10.0,
        }
    }

    /// Design font weight (400/500/600). Test-only until Medium/SemiBold
    /// static faces are added to `assets/fonts`.
    #[cfg(test)]
    pub const fn weight(self) -> u16 {
        match self {
            TextRole::HeadlineLg | TextRole::HeadlineMd | TextRole::HeadlineSm => 600,
            TextRole::TelemetryDisplay | TextRole::TelemetryValue => 500,
            TextRole::LabelMd | TextRole::LabelSm => 500,
            TextRole::BodyLg | TextRole::BodyMd | TextRole::BodySm | TextRole::TelemetryUnit => 400,
        }
    }

    /// Design line height in points (informational; test-only token check).
    #[cfg(test)]
    pub const fn line_height(self) -> f32 {
        match self {
            TextRole::HeadlineLg => 32.0,
            TextRole::HeadlineMd => 24.0,
            TextRole::HeadlineSm => 20.0,
            TextRole::BodyLg => 20.0,
            TextRole::BodyMd => 18.0,
            TextRole::BodySm => 16.0,
            TextRole::TelemetryDisplay => 24.0,
            TextRole::TelemetryValue => 16.0,
            TextRole::TelemetryUnit => 14.0,
            TextRole::LabelMd => 16.0,
            TextRole::LabelSm => 12.0,
        }
    }

    /// Family used by the role. Weight is not encoded yet because only Regular
    /// Inter/JetBrains Mono files are bundled.
    pub fn family(self) -> FontFamily {
        match self {
            TextRole::TelemetryDisplay
            | TextRole::TelemetryValue
            | TextRole::TelemetryUnit
            | TextRole::LabelSm => FontFamily::Monospace,
            _ => FontFamily::Proportional,
        }
    }

    /// Ready-to-use egui font id.
    pub fn font(self) -> FontId {
        FontId::new(self.size(), self.family())
    }
}

/// Validates that every role stays inside the design scale.
pub fn validate_roles() {
    for role in TextRole::ALL {
        assert!(role.size() > 0.0 && role.size() <= 24.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_use_the_design_scale() {
        let sizes: Vec<f32> = TextRole::ALL.iter().map(|r| r.size()).collect();
        assert_eq!(sizes, vec![24.0, 18.0, 14.0, 14.0, 13.0, 12.0, 20.0, 13.0, 11.0, 12.0, 10.0]);
        assert_eq!(TextRole::HeadlineLg.weight(), 600);
        assert_eq!(TextRole::TelemetryValue.weight(), 500);
        assert_eq!(TextRole::TelemetryUnit.weight(), 400);
    }

    #[test]
    fn roles_use_the_right_families() {
        assert_eq!(TextRole::BodyMd.family(), FontFamily::Proportional);
        assert_eq!(TextRole::LabelMd.family(), FontFamily::Proportional);
        assert_eq!(TextRole::LabelSm.family(), FontFamily::Monospace);
        assert_eq!(TextRole::TelemetryDisplay.family(), FontFamily::Monospace);
        assert_eq!(TextRole::HeadlineSm.font().size, 14.0);
    }
}
