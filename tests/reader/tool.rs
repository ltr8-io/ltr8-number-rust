//! What the hub's tests run beside the reader: directories of their own under the temporary
//! directory (`TMPDIR`), copies of a hub's suite, git, and the hub's own tool, `ltr8cases.py`,
//! whose plants the reader must fail.
//!
//! The tool runs on the Python that `LTR8_HUB_TOOLS_PYTHON` names, or `python3`, which must be 3.13
//! or later; one that is older, or a tool that refuses, fails the test that asks it, and skips
//! nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The variable that names the Python the hub's tool runs on.
pub const PYTHON: &str = "LTR8_HUB_TOOLS_PYTHON";

/// A directory of a test's own, removed when it is dropped.
#[derive(Debug)]
pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(what: &str) -> TempDir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("ltr8-reader-{}-{n}-{what}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap_or_else(|e| panic!("{} is not made: {e}", path.display()));
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Copies a directory's files, and the directories within it, to `to`.
pub fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap_or_else(|e| panic!("{} is not made: {e}", to.display()));
    let entries =
        fs::read_dir(from).unwrap_or_else(|e| panic!("{} is not read: {e}", from.display()));
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let into = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &into);
        } else {
            fs::copy(&path, &into)
                .unwrap_or_else(|e| panic!("{} is not copied: {e}", path.display()));
        }
    }
}

/// A copy of a checkout's suite, `conformance/` alone, to plant in: it is read with the commit of
/// the checkout it was copied from.
pub fn copy_suite(root: &Path, what: &str) -> TempDir {
    let dir = TempDir::new(what);
    copy_dir(&root.join("conformance"), &dir.path.join("conformance"));
    dir
}

/// Runs git in a directory, and answers what it wrote, or why it failed.
pub fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let done = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=reader",
            "-c",
            "user.email=reader@localhost",
        ])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .map_err(|e| format!("git did not run: {e}"))?;
    if done.status.success() {
        Ok(String::from_utf8_lossy(&done.stdout).trim().to_string())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&done.stderr).trim()
        ))
    }
}

/// The Python the hub's tool runs on, by the variable or `python3`, with its version, or why
/// none fits.
pub fn python() -> Result<String, String> {
    python_named(std::env::var(PYTHON).ok())
}

/// The Python of a name, or `python3` where none is given, with why it does not fit.
pub fn python_named(named: Option<String>) -> Result<String, String> {
    let python = named
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "python3".to_string());
    let done = Command::new(&python)
        .args([
            "-I",
            "-c",
            "import sys; print('%d.%d' % sys.version_info[:2])",
        ])
        .output()
        .map_err(|e| format!("{python} did not run: {e}; name a Python 3.13 in {PYTHON}"))?;
    let version = String::from_utf8_lossy(&done.stdout).trim().to_string();
    let parts: Vec<u32> = version.split('.').filter_map(|p| p.parse().ok()).collect();
    if !done.status.success() || parts.len() != 2 {
        return Err(format!(
            "{python} gave no version; name a Python 3.13 in {PYTHON}"
        ));
    }
    if (parts[0], parts[1]) < (3, 13) {
        return Err(format!(
            "{python} is Python {version}, and the hub's tool needs 3.13 or later: name one in \
             {PYTHON}"
        ));
    }
    Ok(python)
}

/// The hub's tool plants faults of a kind in a copy of the suite at `root`, written to `out`'s
/// `conformance/cases`; it answers the tool's notes, one a fault, or why it failed.
pub fn plant(root: &Path, kind: &str, out: &Path) -> Result<Vec<String>, String> {
    let python = python()?;
    let tool = root.join("conformance/tools/ltr8cases.py");
    let cases = out.join("conformance/cases");
    let done = Command::new(&python)
        .arg("-I")
        .arg(&tool)
        .args(["plant", "--kind", kind, "--cases"])
        .arg(root.join("conformance/cases"))
        .arg("--out")
        .arg(&cases)
        .output()
        .map_err(|e| format!("{python} did not run: {e}"))?;
    if !done.status.success() {
        return Err(format!(
            "the hub's tool refused to plant {kind}: {}",
            String::from_utf8_lossy(&done.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&done.stdout)
        .lines()
        .map(str::to_string)
        .filter(|l| !l.is_empty())
        .collect())
}
