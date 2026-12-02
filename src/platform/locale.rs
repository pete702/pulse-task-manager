//! OS locale badge for the shell.
#[cfg(target_os = "windows")]
use std::sync::OnceLock;

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn real_locale_upper() -> String {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            // LOCALE_NAME_MAX_LENGTH is 85; a longer buffer truncates real locale names.
            let mut buf = [0u16; 85];
            use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
            let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), 85) };
            if len > 1 && (len as usize) <= buf.len() {
                let raw = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
                let up = raw.to_ascii_uppercase();
                if !up.is_empty() {
                    return up;
                }
            }
            "EN-US".to_owned()
        })
        .clone()
}

/// Bare short code for the shell (e.g., "EN-US").
#[cfg(target_os = "windows")]
pub fn os_locale_short() -> &'static str {
    static SHORT_CACHE: OnceLock<String> = OnceLock::new();
    SHORT_CACHE.get_or_init(real_locale_upper).as_str()
}

#[cfg(not(target_os = "windows"))]
pub fn os_locale_short() -> &'static str {
    "EN-US"
}

#[cfg(test)]
mod tests {
    use super::os_locale_short;

    #[test]
    fn locale_badge_is_never_empty() {
        let s = os_locale_short();
        assert!(!s.is_empty());
        assert!(s.is_ascii(), "locale tag must stay ASCII: {s}");
    }
}
