//! Recursive file collection with hidden-file and depth filters.

use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct WalkOptions {
    pub hidden: bool,
    pub max_depth: Option<usize>,
}

impl Default for WalkOptions {
    fn default() -> Self {
        WalkOptions {
            hidden: false,
            max_depth: None,
        }
    }
}

/// Collect regular files below `root`, returned relative to `root` with `/`
/// separators and sorted lexicographically. `.git` directories and symlinks
/// are always skipped.
pub fn collect(root: &Path, opts: &WalkOptions) -> Vec<String> {
    let mut out = Vec::new();
    visit(root, root, opts, 0, &mut out);
    out.sort();
    out
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

fn display_path(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.to_string_lossy().replace('\\', "/")
}

fn within_depth(opts: &WalkOptions, depth: usize) -> bool {
    opts.max_depth.map(|max| depth <= max).unwrap_or(true)
}

fn visit(root: &Path, dir: &Path, opts: &WalkOptions, depth: usize, out: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let name_os = entry.file_name();
        let name = name_os.to_string_lossy();
        if name == ".git" {
            continue;
        }
        if !opts.hidden && is_hidden(&name) {
            continue;
        }
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        let next_depth = depth + 1;
        if file_type.is_dir() {
            if within_depth(opts, next_depth) {
                visit(root, &path, opts, next_depth, out);
            }
        } else if file_type.is_file() && within_depth(opts, next_depth) {
            out.push(display_path(root, &path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "peek-cli-walk-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn skips_hidden_and_git_entries_by_default() {
        let root = temp_root("hidden");
        fs::write(root.join("visible.txt"), "ok").unwrap();
        fs::write(root.join(".secret"), "shh").unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join(".git/config"), "x").unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();

        let files = collect(&root, &WalkOptions::default());
        assert_eq!(
            files,
            vec!["src/main.rs".to_string(), "visible.txt".to_string()]
        );

        let opts = WalkOptions {
            hidden: true,
            max_depth: None,
        };
        let with_hidden = collect(&root, &opts);
        assert!(with_hidden.contains(&".secret".to_string()));
        assert!(!with_hidden.iter().any(|p| p.starts_with(".git/")));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn respects_max_depth() {
        let root = temp_root("depth");
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::write(root.join("top.txt"), "1").unwrap();
        fs::write(root.join("a/mid.txt"), "2").unwrap();
        fs::write(root.join("a/b/deep.txt"), "3").unwrap();

        let opts = WalkOptions {
            hidden: false,
            max_depth: Some(1),
        };
        assert_eq!(collect(&root, &opts), vec!["top.txt".to_string()]);

        let opts = WalkOptions {
            hidden: false,
            max_depth: Some(2),
        };
        assert_eq!(
            collect(&root, &opts),
            vec!["a/mid.txt".to_string(), "top.txt".to_string()]
        );

        fs::remove_dir_all(&root).unwrap();
    }
}
