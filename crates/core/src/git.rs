//! Read-only git status. The porcelain parser is pure; the process helpers are native-only.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GitFile {
    pub code: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GitStatus {
    pub branch: String,
    pub upstream: String,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<GitFile>,
    pub available: bool,
    pub detail: String,
}

impl GitStatus {
    pub fn unavailable(detail: impl Into<String>) -> Self {
        Self {
            branch: String::new(),
            upstream: String::new(),
            ahead: 0,
            behind: 0,
            files: Vec::new(),
            available: false,
            detail: detail.into(),
        }
    }
}

pub fn parse_porcelain(text: &str) -> GitStatus {
    let mut status = GitStatus {
        branch: String::new(),
        upstream: String::new(),
        ahead: 0,
        behind: 0,
        files: Vec::new(),
        available: true,
        detail: String::new(),
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            parse_branch(&mut status, rest);
            continue;
        }
        if line.len() < 4 {
            continue;
        }
        let code = line[..2].to_string();
        let mut path = line[3..].trim().to_string();
        if let Some((_, next)) = path.split_once(" -> ") {
            path = next.to_string();
        }
        if path.starts_with('"') && path.ends_with('"') && path.len() >= 2 {
            path = path[1..path.len() - 1].to_string();
        }
        status.files.push(GitFile { code, path });
    }
    status
}

fn parse_branch(status: &mut GitStatus, rest: &str) {
    let (head, meta) = rest
        .rsplit_once(" [")
        .map(|(head, meta)| (head, Some(meta.trim_end_matches(']'))))
        .unwrap_or((rest, None));
    if let Some((branch, upstream)) = head.split_once("...") {
        status.branch = branch.to_string();
        status.upstream = upstream.to_string();
    } else {
        status.branch = head.to_string();
    }
    if let Some(meta) = meta {
        for part in meta.split(',') {
            let part = part.trim();
            if let Some(n) = part.strip_prefix("ahead ") {
                status.ahead = n.parse().unwrap_or(0);
            } else if let Some(n) = part.strip_prefix("behind ") {
                status.behind = n.parse().unwrap_or(0);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn git_status(path: &std::path::Path) -> Result<GitStatus, String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["status", "--porcelain=v1", "-b"])
        .output()
        .map_err(|err| err.to_string())?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(if err.trim().is_empty() {
            "git status failed".into()
        } else {
            err.trim().to_string()
        });
    }
    Ok(parse_porcelain(&String::from_utf8_lossy(&output.stdout)))
}

#[cfg(target_arch = "wasm32")]
pub fn git_status(path: &std::path::Path) -> Result<GitStatus, String> {
    let _ = path;
    Err("git status runs on the desktop app".into())
}

/// Prefer `wanted` when it is still in the status list; otherwise the first path.
pub fn resolve_diff_file(status: &GitStatus, wanted: &str) -> String {
    if !wanted.is_empty() && status.files.iter().any(|file| file.path == wanted) {
        return wanted.to_string();
    }
    status
        .files
        .first()
        .map(|file| file.path.clone())
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn diff_file(repo: &std::path::Path, file: &str) -> Result<String, String> {
    if file.contains('\0') || file.split('/').any(|part| part == "..") {
        return Err("refusing that path".into());
    }
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["diff", "HEAD", "--", file])
        .output()
        .map_err(|err| err.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    if !text.trim().is_empty() {
        return Ok(text);
    }
    // --no-index compares against an empty file; Windows uses NUL, not /dev/null.
    let empty = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let untracked = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["diff", "--no-index", "--", empty, file])
        .output()
        .map_err(|err| err.to_string())?;
    // git exits 1 when the files differ; stdout still holds the diff.
    Ok(String::from_utf8_lossy(&untracked.stdout).to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn diff_file(repo: &std::path::Path, file: &str) -> Result<String, String> {
    let _ = (repo, file);
    Err("git diff runs on the desktop app".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branch_counts_and_renames() {
        let text = "\
## main...origin/main [ahead 1, behind 2]
 M src/lib.rs
?? new.txt
R  old.rs -> src/new.rs
";
        let status = parse_porcelain(text);
        assert_eq!(status.branch, "main");
        assert_eq!(status.upstream, "origin/main");
        assert_eq!(status.ahead, 1);
        assert_eq!(status.behind, 2);
        assert_eq!(status.files.len(), 3);
        assert_eq!(status.files[2].path, "src/new.rs");
        assert_eq!(status.files[2].code, "R ");
    }

    #[test]
    fn resolve_diff_file_keeps_wanted_or_falls_back() {
        let status = parse_porcelain(
            "## main\n M src/lib.rs\n?? new.txt\n",
        );
        assert_eq!(resolve_diff_file(&status, "new.txt"), "new.txt");
        assert_eq!(resolve_diff_file(&status, "gone.rs"), "src/lib.rs");
        assert_eq!(resolve_diff_file(&status, ""), "src/lib.rs");
        assert_eq!(
            resolve_diff_file(&GitStatus::unavailable("none"), "x"),
            ""
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn diff_file_shows_untracked_and_tracked_changes() {
        let dir = std::env::temp_dir().join(format!(
            "runemate-git-diff-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        run_git(&dir, &["init"]);
        run_git(&dir, &["config", "user.email", "test@example.com"]);
        run_git(&dir, &["config", "user.name", "Test"]);
        // Avoid depending on the global init.defaultBranch.
        run_git(&dir, &["checkout", "-b", "main"]);

        std::fs::write(dir.join("tracked.txt"), "one\n").unwrap();
        run_git(&dir, &["add", "tracked.txt"]);
        run_git(&dir, &["commit", "-m", "init"]);
        std::fs::write(dir.join("tracked.txt"), "two\n").unwrap();

        let tracked = diff_file(&dir, "tracked.txt").unwrap();
        assert!(
            tracked.contains("-one") && tracked.contains("+two"),
            "expected HEAD diff, got {tracked:?}"
        );

        std::fs::write(dir.join("fresh.txt"), "hello untracked\n").unwrap();
        let untracked = diff_file(&dir, "fresh.txt").unwrap();
        assert!(
            untracked.contains("hello untracked"),
            "expected untracked diff via empty file, got {untracked:?}"
        );
        assert!(
            untracked.contains("fresh.txt") || untracked.contains("+hello"),
            "diff should mention the file or added line: {untracked:?}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn diff_file_rejects_traversal() {
        let err = diff_file(std::path::Path::new("."), "../secret").unwrap_err();
        assert!(err.contains("refusing"), "{err}");
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn run_git(dir: &std::path::Path, args: &[&str]) {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .expect("git");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
