//! Font setup for the PULSE Obsidian Cyan Cockpit theme.
//! Inter and JetBrains Mono are embedded from `assets/fonts` and licensed
//! under the SIL Open Font License 1.1 (see FONT_LICENSE below).

use eframe::egui;
use std::path::Path;

/// Embedded proportional typeface: Inter Regular (SIL OFL 1.1).
pub const INTER_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
/// Embedded monospace typeface: JetBrains Mono Regular (SIL OFL 1.1).
pub const JETBRAINS_MONO_TTF: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
/// Complete license text shipped with the two embedded fonts.
pub const FONT_LICENSE: &str = include_str!("../assets/fonts/Inter-JetBrainsMono-OFL.txt");

/// Maximum bytes allowed for a single font file (16 MB).
pub const MAX_FONT_BYTES: u64 = 16_000_000;

/// TrueType files start with the big-endian version 0x00010000 (or the Apple
/// `true` tag). Validate the header, the table count and that every table range
/// fits inside the payload, so a truncated or foreign file never reaches egui.
pub(crate) fn is_valid_sfnt(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    let version = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if version != 0x0001_0000 && &bytes[0..4] != b"true" {
        return false;
    }
    let tables = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    if tables == 0 || tables > 4096 {
        return false;
    }
    let dir_end = 12 + tables * 16;
    if dir_end > bytes.len() {
        return false;
    }
    let file_len = bytes.len() as u64;
    (0..tables).all(|i| {
        let rec = &bytes[12 + i * 16..12 + i * 16 + 16];
        let offset = u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]) as u64;
        let length = u32::from_be_bytes([rec[12], rec[13], rec[14], rec[15]]) as u64;
        offset.saturating_add(length) <= file_len
    })
}

/// Reads a font file only when its metadata reports a non-empty regular file within
/// `MAX_FONT_BYTES` and the payload is a structurally valid sfnt.
pub(crate) fn read_font_bounded(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FONT_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() as u64 > MAX_FONT_BYTES || !is_valid_sfnt(&bytes) {
        return None;
    }
    Some(bytes)
}

/// Installs the embedded fonts as the default proportional and monospace faces.
/// System fonts are consulted only if an embedded payload ever fails validation.
pub fn setup_fonts(ctx: &egui::Context) {
    debug_assert!(FONT_LICENSE.contains("SIL OPEN FONT LICENSE"));
    let mut fonts = egui::FontDefinitions::default();

    if is_valid_sfnt(INTER_TTF) {
        fonts.font_data.insert("inter".to_owned(), egui::FontData::from_owned(INTER_TTF.to_vec()));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "inter".to_owned());
    } else if let Some(data) = read_font_bounded(Path::new(r"C:\Windows\Fonts\segoeui.ttf")) {
        fonts.font_data.insert("segoe_ui".to_owned(), egui::FontData::from_owned(data));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
    }

    if is_valid_sfnt(JETBRAINS_MONO_TTF) {
        fonts.font_data.insert(
            "jetbrains_mono".to_owned(),
            egui::FontData::from_owned(JETBRAINS_MONO_TTF.to_vec()),
        );
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "jetbrains_mono".to_owned());
    } else if let Some(data) = read_font_bounded(Path::new(r"C:\Windows\Fonts\consola.ttf")) {
        fonts.font_data.insert("consolas".to_owned(), egui::FontData::from_owned(data));
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }

    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_fonts_are_structurally_valid_sfnt() {
        assert_eq!(&INTER_TTF[..4], &[0, 1, 0, 0]);
        assert_eq!(&JETBRAINS_MONO_TTF[..4], &[0, 1, 0, 0]);
        assert!(is_valid_sfnt(INTER_TTF));
        assert!(is_valid_sfnt(JETBRAINS_MONO_TTF));
    }

    #[test]
    fn sfnt_validation_rejects_foreign_and_truncated_payloads() {
        assert!(!is_valid_sfnt(&[]));
        assert!(!is_valid_sfnt(&[0, 1, 0, 0]));
        // OTTO (CFF outlines) and collections are not TrueType payloads.
        assert!(!is_valid_sfnt(&[0x4F, 0x54, 0x54, 0x4F, 0, 1, 0, 0, 0, 0, 0, 0]));
        assert!(!is_valid_sfnt(&[b't', b't', b'c', b'f', 0, 1, 0, 0, 0, 0, 0, 0]));
        // A header that claims zero tables, and one whose directory is larger
        // than the file, are both rejected.
        assert!(!is_valid_sfnt(&[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!is_valid_sfnt(&[0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0]));
        // A table record that runs past the end of the payload, then one that fits.
        let mut table = vec![0u8; 12 + 16];
        table[0..4].copy_from_slice(&[0, 1, 0, 0]);
        table[4..6].copy_from_slice(&1u16.to_be_bytes());
        table[24..28].copy_from_slice(&100u32.to_be_bytes());
        assert!(!is_valid_sfnt(&table));
        table[24..28].copy_from_slice(&4u32.to_be_bytes());
        assert!(is_valid_sfnt(&table));
    }

    #[test]
    fn bundled_notice_is_sil_open_font_license() {
        assert!(FONT_LICENSE.contains("SIL OPEN FONT LICENSE"));
    }
}
