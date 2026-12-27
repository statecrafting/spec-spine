//! Whether Git tracks the engine in the project tool directory (spec 251).
//!
//! The index is read whole and compared here. Git's own case folding covers
//! ASCII only, while a file system may also open `spec-spine` under a name that
//! differs in other letters.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

/// Why the file may not be run.
#[derive(Debug)]
pub enum Refusal {
    /// The index holds this path: the file, or a link or submodule on the way.
    Tracked(String),
    /// Git could not be asked, or its answer does not settle it.
    Unknown(String),
}

/// As many links as a path may lead through, as on Linux.
const MAX_LINKS: usize = 40;

/// Variables that would point Git at another repository or index, or change
/// what it lists.
const REDIRECTS: [&str; 13] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_LITERAL_PATHSPECS",
    "GIT_GLOB_PATHSPECS",
    "GIT_NOGLOB_PATHSPECS",
    "GIT_ICASE_PATHSPECS",
    "GIT_CONFIG",
];

/// One question to Git in `dir`. Nothing the repository's configuration names
/// is started: no file system monitor, no hook, no transport.
fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>, Refusal> {
    let mut c = Command::new("git");
    for v in REDIRECTS {
        c.env_remove(v);
    }
    let out = c
        .args(["--no-pager", "-c", "core.fsmonitor="])
        .args(["-c", "core.hooksPath=/dev/null"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "none")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| Refusal::Unknown(format!("git did not start: {e}")))?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(Refusal::Unknown(
        said.lines().next().unwrap_or("git failed").to_string(),
    ))
}

/// One line of output, which is a path.
fn line(bytes: Vec<u8>) -> Result<String, Refusal> {
    let mut s = String::from_utf8(bytes)
        .map_err(|_| Refusal::Unknown("a path is not valid UTF-8".into()))?;
    if s.ends_with('\n') {
        s.pop();
    }
    if s.ends_with('\r') {
        s.pop();
    }
    Ok(s)
}

/// A name with its case removed. Upper case first, because some letters
/// (U+017F, U+0131) meet their ASCII form only there. The characters HFS+ leaves
/// out of a comparison are dropped.
fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !matches!(c, '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{206a}'..='\u{206f}' | '\u{feff}')
        })
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect()
}

fn real(path: &Path) -> Result<PathBuf, Refusal> {
    std::fs::canonicalize(path)
        .map_err(|e| Refusal::Unknown(format!("cannot follow {}: {e}", path.display())))
}

/// A work tree and what its index holds.
struct Tree {
    /// The repository root the launcher works for, and its name in the index
    /// (empty, or ending in `/`).
    root: PathBuf,
    prefix: String,
    /// The top of the work tree.
    top: PathBuf,
    index: HashSet<String>,
}

impl Tree {
    fn read(root: &Path) -> Result<Tree, Refusal> {
        let root = real(root)?;
        let top = PathBuf::from(line(git(&root, &["rev-parse", "--show-toplevel"])?)?);
        let prefix = line(git(&root, &["rev-parse", "--show-prefix"])?)?;
        let top = real(&top)?;
        let index = git(&top, &["ls-files", "-z", "--cached"])?
            .split(|b| *b == 0)
            .filter(|e| !e.is_empty())
            .map(|e| fold(&String::from_utf8_lossy(e)))
            .collect();
        Ok(Tree {
            root,
            prefix,
            top,
            index,
        })
    }

    /// The name `path` has in the index, or `None` outside the work tree.
    fn name(&self, path: &Path) -> Result<Option<String>, Refusal> {
        let (prefix, rest) = if let Ok(rest) = path.strip_prefix(&self.root) {
            (self.prefix.as_str(), rest)
        } else if let Ok(rest) = path.strip_prefix(&self.top) {
            ("", rest)
        } else {
            return Ok(None);
        };
        let mut parts = Vec::new();
        for c in rest.components() {
            // One name can be written in several Unicode forms, and the index
            // may hold another than the file system gives.
            match c.as_os_str().to_str().filter(|s| s.is_ascii()) {
                Some(s) => parts.push(s),
                None => {
                    return Err(Refusal::Unknown(format!(
                        "the name {} cannot be compared with the index",
                        path.display()
                    )));
                }
            }
        }
        Ok(Some(format!("{prefix}{}", parts.join("/"))))
    }

    /// Refuse when the index holds `path` or anything above it. Files below a
    /// directory do not put the directory itself in the index.
    fn admit(&self, path: &Path) -> Result<(), Refusal> {
        let Some(name) = self.name(path)? else {
            return Ok(());
        };
        let folded = fold(&name);
        let ends = folded.match_indices('/').map(|(i, _)| i);
        for end in ends.chain([folded.len()]) {
            if self.index.contains(&folded[..end]) {
                return Err(Refusal::Tracked(name));
            }
        }
        Ok(())
    }
}

/// `Ok` when Git answers that it tracks neither `<root>/<dir>/<file>` nor
/// anything on the way to the file that this path opens.
pub fn admit(root: &Path, dir: &str, file: &str) -> Result<(), Refusal> {
    let tree = Tree::read(root)?;
    let mut at = tree.root.clone();
    // What is still to be walked, the next name last.
    let mut left: Vec<OsString> = vec![file.into(), dir.into()];
    let mut links = 0;
    while let Some(next) = left.pop() {
        if next == ".." {
            at.pop();
            continue;
        }
        let here = at.join(&next);
        tree.admit(&here)?;
        let meta = std::fs::symlink_metadata(&here)
            .map_err(|e| Refusal::Unknown(format!("cannot read {}: {e}", here.display())))?;
        if !meta.is_symlink() {
            // Resolved again for the spelling the file system stores.
            at = real(&here)?;
            continue;
        }
        links += 1;
        if links > MAX_LINKS {
            return Err(Refusal::Unknown(format!(
                "{} leads through too many links",
                here.display()
            )));
        }
        let to = std::fs::read_link(&here)
            .map_err(|e| Refusal::Unknown(format!("cannot read {}: {e}", here.display())))?;
        if to.has_root() || to.is_absolute() {
            let whole = at.join(&to);
            let base = whole.ancestors().last().unwrap_or(&whole);
            at = real(base)?;
        }
        let names = to.components().filter_map(|c| match c {
            Component::Normal(n) => Some(n.to_os_string()),
            Component::ParentDir => Some("..".into()),
            _ => None,
        });
        let names: Vec<OsString> = names.collect();
        left.extend(names.into_iter().rev());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::fold;

    #[test]
    fn names_that_one_file_system_opens_as_one_are_equal() {
        for other in [
            ".BIN/Spec-Spine",
            ".bin/\u{17f}pec-\u{17f}pine",
            ".b\u{200d}in/spec-spine",
        ] {
            assert_eq!(fold(other), ".bin/spec-spine", "{other:?}");
        }
        assert_ne!(fold(".bin/spec-spine2"), ".bin/spec-spine");
    }
}
