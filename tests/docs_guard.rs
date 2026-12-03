#![allow(clippy::uninlined_format_args)]
use std::fs;
use std::path::Path;

const MAX_MD_LINES: usize = 120;
const MAX_MD_BYTES: usize = 8_192;
/// CHANGELOG keeps the recent release history, so it gets a larger budget.
const MAX_CHANGELOG_LINES: usize = 300;
const MAX_CHANGELOG_BYTES: usize = 24_576;
const MAX_RS_LINES: usize = 450;

const DOC_FILES: &[&str] = &["README.md", "ARCHITECTURE.md", "CHANGELOG.md"];

const FORBIDDEN_TOKENS: &[&str] = &[
    "../PULSE_",
    "..\\PULSE_",
    "PULSE_BUILDS",
    "PULSE_BACKUPS",
    "PULSE_LATEST",
    "SHA-256",
    "### Verified",
    "pulse-manager/pulse_manager",
    "0.9 MB",
    "4.4 MB",
    "0.37 ms",
    "100% Anti-Cheat",
    "free forever",
    "rustfmt::skip",
    "/releases/download/v0.1.14",
    "/releases/tag/v0.1.14",
];

const SOURCE_FILES: &[&str] = &["Cargo.toml", "tests/docs_guard.rs"];

const TEXT_EXTS: &[&str] = &["rs", "toml", "md", "yml", "yaml", "json", "txt", "rc", "manifest"];
const SKIP_DIRS: &[&str] = &[".git", "target"];

fn is_text_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| TEXT_EXTS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn should_skip_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|name| SKIP_DIRS.iter().any(|skip| name.eq_ignore_ascii_case(skip)))
        .unwrap_or(false)
}

fn is_cyrillic(ch: char) -> bool {
    ('\u{0400}'..='\u{052F}').contains(&ch)
}

fn walk_text_files(root: &Path, files: &mut Vec<std::path::PathBuf>) {
    if root.is_dir() {
        for entry in
            fs::read_dir(root).unwrap_or_else(|_| panic!("Failed to read dir: {}", root.display()))
        {
            let entry = entry.unwrap();
            let path = entry.path();
            if should_skip_dir(&path) {
                continue;
            }
            if path.is_dir() {
                walk_text_files(&path, files);
            } else if is_text_file(&path) {
                files.push(path);
            }
        }
    }
}

fn check_text_file(path: &Path, rel: &str) {
    let content = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
    assert!(!content.contains('\0'), "{} contains NUL byte(s)", rel);
    assert!(!content.chars().any(is_cyrillic), "{} contains Cyrillic characters", rel);
}

#[test]
fn markdown_docs_respect_size_and_content_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for rel in DOC_FILES {
        let path = root.join(rel);
        let content = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
        let (max_lines, max_bytes) = if *rel == "CHANGELOG.md" {
            (MAX_CHANGELOG_LINES, MAX_CHANGELOG_BYTES)
        } else {
            (MAX_MD_LINES, MAX_MD_BYTES)
        };
        let line_count = content.lines().count();
        let byte_count = content.len();
        assert!(
            line_count <= max_lines,
            "{} has {} lines, exceeding limit of {}",
            rel,
            line_count,
            max_lines
        );
        assert!(
            byte_count <= max_bytes,
            "{} has {} bytes, exceeding limit of {}",
            rel,
            byte_count,
            max_bytes
        );
        for token in FORBIDDEN_TOKENS {
            assert!(!content.contains(token), "{} contains forbidden token: {:?}", rel, token);
        }
        // README.md must link to latest release, not a specific version
        if *rel == "README.md" {
            assert!(
                content.contains("https://github.com/pete702/pulse-task-manager/releases/latest"),
                "README.md must contain latest release link"
            );
        }
        check_text_file(&path, rel);
    }
}

#[test]
fn source_files_have_no_nul_or_cyrillic() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for rel in SOURCE_FILES {
        check_text_file(&root.join(rel), rel);
    }
}

#[test]
fn all_text_files_no_nul_or_cyrillic() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    walk_text_files(root, &mut files);
    for path in &files {
        let rel = path.strip_prefix(root).unwrap_or(path).display().to_string();
        check_text_file(path, &rel);
    }
}

#[test]
fn all_markdown_docs_are_strict_ascii() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for rel in DOC_FILES {
        let path = root.join(rel);
        let bytes =
            fs::read(&path).unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
        assert!(bytes.iter().all(|b| b.is_ascii()), "{} contains non-ASCII byte(s)", rel);
    }
}

#[test]
fn all_rs_files_under_src_and_tests_respect_line_limit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["src", "tests"] {
        walk_text_files(&root.join(dir), &mut files);
    }
    for path in &files {
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            let content = fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
            let line_count = content.lines().count();
            let rel = path.strip_prefix(root).unwrap_or(path).display().to_string();
            assert!(
                line_count <= MAX_RS_LINES,
                "{} has {} lines, exceeding limit of {}",
                rel,
                line_count,
                MAX_RS_LINES
            );
        }
    }
}

#[test]
fn all_rs_files_under_src_and_tests_are_strict_ascii() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["src", "tests"] {
        walk_text_files(&root.join(dir), &mut files);
    }
    for path in &files {
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let bytes =
            fs::read(path).unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
        let rel = path.strip_prefix(root).unwrap_or(path).display().to_string();
        assert!(bytes.iter().all(|b| b.is_ascii()), "{} contains non-ASCII byte(s)", rel);
    }
}

#[test]
fn no_allow_dead_code_in_src() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    walk_text_files(&root.join("src"), &mut files);
    for path in &files {
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            let content = fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
            let rel = path.strip_prefix(root).unwrap_or(path).display().to_string();
            assert!(!content.contains("allow(dead_code)"), "{} contains allow(dead_code)", rel);
        }
    }
}

#[test]
fn no_rustfmt_skip_in_src() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    walk_text_files(&root.join("src"), &mut files);
    for path in &files {
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            let content = fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
            assert!(
                !content.contains("rustfmt::skip"),
                "{} contains rustfmt::skip",
                path.display()
            );
        }
    }
}
