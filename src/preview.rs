//! Read and render a bounded preview of a file.

use std::fs;
use std::path::Path;

const BINARY_SNIFF_BYTES: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    Text {
        lines: Vec<String>,
        omitted: usize,
    },
    Binary {
        bytes: u64,
    },
    Unreadable {
        reason: String,
    },
}

impl Preview {
    /// Read at most `max_lines` lines of `path`, truncating each line to
    /// `max_line_chars` characters. Files containing a NUL byte in the first
    /// 8 KiB are reported as binary.
    pub fn read(path: &Path, max_lines: usize, max_line_chars: usize) -> Preview {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) => {
                return Preview::Unreadable {
                    reason: err.to_string(),
                };
            }
        };
        let size = bytes.len() as u64;
        if bytes.iter().take(BINARY_SNIFF_BYTES).any(|&b| b == 0) {
            return Preview::Binary { bytes: size };
        }
        let text = String::from_utf8_lossy(&bytes);
        let all: Vec<&str> = text.lines().collect();
        let total = all.len();
        let lines: Vec<String> = all
            .into_iter()
            .take(max_lines)
            .map(|line| truncate(line.trim_end_matches('\r'), max_line_chars))
            .collect();
        let omitted = total.saturating_sub(lines.len());
        Preview::Text { lines, omitted }
    }

    /// Render the preview as numbered lines no wider than `width` characters.
    pub fn render(&self, width: usize) -> Vec<String> {
        let width = width.max(20);
        match self {
            Preview::Text { lines, omitted } => {
                if lines.is_empty() {
                    return vec!["(empty file)".to_string()];
                }
                let mut out = Vec::with_capacity(lines.len() + 1);
                for (i, line) in lines.iter().enumerate() {
                    let number = format!("{:>4} | ", i + 1);
                    let room = width.saturating_sub(number.chars().count());
                    out.push(format!("{}{}", number, truncate(line, room)));
                }
                if *omitted > 0 {
                    let suffix = if *omitted == 1 { "" } else { "s" };
                    out.push(format!("     | ... {} more line{}", omitted, suffix));
                }
                out
            }
            Preview::Binary { bytes } => vec![format!("(binary file, {} bytes)", bytes)],
            Preview::Unreadable { reason } => vec![format!("(cannot read: {})", reason)],
        }
    }
}

fn truncate(line: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = line.chars().count();
    if count <= max_chars {
        return line.to_string();
    }
    if max_chars <= 3 {
        return line.chars().take(max_chars).collect();
    }
    let mut out: String = line.chars().take(max_chars - 3).collect();
    out.push_str("...");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(tag: &str, bytes: &[u8]) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "peek-cli-preview-{tag}-{}-{nanos}.txt",
            std::process::id()
        ));
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn reads_text_with_line_limit_and_omission_marker() {
        let path = temp_file("text", b"one\ntwo\nthree\nfour\nfive\n");
        let preview = Preview::read(&path, 3, 100);
        match &preview {
            Preview::Text { lines, omitted } => {
                assert_eq!(lines, &vec!["one".to_string(), "two".to_string(), "three".to_string()]);
                assert_eq!(*omitted, 2);
            }
            other => panic!("expected text preview, got {other:?}"),
        }
        let rendered = preview.render(40);
        assert_eq!(rendered.len(), 4);
        assert!(rendered[3].contains("2 more lines"));
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn truncates_long_lines_to_width() {
        let path = temp_file("long", b"abcdefghijklmnopqrstuvwxyz\n");
        let preview = Preview::read(&path, 5, 100);
        let rendered = preview.render(20);
        assert_eq!(rendered.len(), 1);
        assert_eq!(rendered[0].chars().count(), 20);
        assert!(rendered[0].ends_with("..."));
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn detects_binary_and_unreadable_files() {
        let path = temp_file("bin", b"ELF\0\0rest");
        let preview = Preview::read(&path, 5, 10);
        assert!(matches!(preview, Preview::Binary { bytes: 9 }));
        assert!(preview.render(40)[0].contains("binary file"));
        fs::remove_file(&path).unwrap();

        let missing = Preview::read(Path::new("/nonexistent/peek-cli-file"), 5, 10);
        assert!(matches!(missing, Preview::Unreadable { .. }));
        assert!(missing.render(40)[0].contains("cannot read"));
    }
}
