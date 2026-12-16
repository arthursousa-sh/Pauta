//! Read-only view of an Obsidian vault: its notes, the `[[links]]` between them and
//! the Pauta boards each note names in `pauta_quadro` (ADR 0011). Nothing here writes.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::error::IoContext;
use crate::fields::get_list;
use crate::frontmatter::Doc;
use crate::{Error, Result};

/// The scan stops here and says so, instead of freezing the window on a huge folder.
pub const MAX_NOTES: usize = 5000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VaultNoteInfo {
    /// Relative to the vault, with `/`.
    pub path: String,
    /// File name without `.md`.
    pub title: String,
    /// First path segment; empty at the vault root.
    pub folder: String,
    /// Board ids from `pauta_quadro` (text or list).
    pub boards: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VaultIndex {
    pub notes: Vec<VaultNoteInfo>,
    /// Undirected edges as indexes into `notes`, smaller index first.
    pub links: Vec<(usize, usize)>,
    /// More than [`MAX_NOTES`] notes: only the first ones were read.
    pub truncated: bool,
}

/// Every note's path relative to `root`, sorted. Folders starting with `.` are skipped,
/// and so are symbolic links, which could point outside the vault or loop.
fn note_paths(root: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut first = true;
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            // The vault itself must be readable; an unreadable subfolder is skipped.
            Err(e) if first => return Err(e).at(root),
            Err(_) => continue,
        };
        first = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') || kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() && name.to_lowercase().ends_with(".md") {
                let rel = entry.path().strip_prefix(root).unwrap_or(&entry.path()).to_path_buf();
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    Ok(out)
}

fn title_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name[..name.len() - 3].to_string()
}

/// Each board once, in the order written: the interface keys its blocks by board id.
fn boards_of(doc: &Doc) -> Vec<String> {
    let mut boards = doc.fields().map(|m| get_list(&m, "pauta_quadro")).unwrap_or_default();
    let mut seen = BTreeSet::new();
    boards.retain(|b| seen.insert(b.clone()));
    boards
}

fn read_lossy(path: &Path) -> Result<String> {
    Ok(String::from_utf8_lossy(&std::fs::read(path).at(path)?).into_owned())
}

pub fn scan(root: &Path) -> Result<VaultIndex> {
    let mut paths = note_paths(root)?;
    let truncated = paths.len() > MAX_NOTES;
    paths.truncate(MAX_NOTES);
    let resolver = Resolver::new(&paths);
    let position: HashMap<&str, usize> = paths.iter().enumerate().map(|(i, p)| (p.as_str(), i)).collect();
    let mut notes = Vec::with_capacity(paths.len());
    let mut links = BTreeSet::new();
    for (i, path) in paths.iter().enumerate() {
        // A file that vanished between listing and reading is still a node, just empty.
        let doc = Doc::parse(&read_lossy(&root.join(path)).unwrap_or_default());
        for target in link_targets(doc.body()) {
            if let Some(&j) = resolver.resolve(&target).and_then(|p| position.get(p))
                && j != i
            {
                links.insert((i.min(j), i.max(j)));
            }
        }
        notes.push(VaultNoteInfo {
            title: title_of(path),
            folder: path.split_once('/').map_or(String::new(), |(f, _)| f.to_string()),
            boards: boards_of(&doc),
            path: path.clone(),
        });
    }
    Ok(VaultIndex {
        notes,
        links: links.into_iter().collect(),
        truncated,
    })
}

/// The targets of `[[target|alias]]`, `[[target#heading]]`, `[[target^block]]` and
/// `![[embed]]`, in order, outside fenced code and inline code.
pub fn link_targets(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    // The open fence: its character and length. Any indentation opens one, since a fence
    // nested in a list is indented; it closes, as in Markdown, only on a line of the same
    // character, at least as long, with nothing after it.
    let mut fence: Option<(char, usize)> = None;
    for line in body.lines() {
        let trimmed = line.trim_start();
        let mark = trimmed.chars().next().filter(|c| matches!(c, '`' | '~'));
        let run = mark.map_or(0, |m| trimmed.chars().take_while(|&c| c == m).count());
        match fence {
            None if run >= 3 => {
                fence = mark.map(|m| (m, run));
                continue;
            }
            Some((m, n)) => {
                if mark == Some(m) && run >= n && trimmed[run..].trim().is_empty() {
                    fence = None;
                }
                continue;
            }
            None => {}
        }
        // Even segments between backticks are outside inline code.
        for text in line.split('`').step_by(2) {
            let mut rest = text;
            while let Some(start) = rest.find("[[") {
                let after = &rest[start + 2..];
                let Some(end) = after.find("]]") else { break };
                let inner = &after[..end];
                // Inside a table Obsidian writes the alias bar as `\|`.
                let target = inner
                    .split(['|', '#', '^'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches('\\')
                    .trim();
                if !target.is_empty() {
                    out.push(target.to_string());
                }
                rest = &after[end + 2..];
            }
        }
    }
    out
}

/// Obsidian's rule for `[[target]]`: a target with `/` names a path, one without names
/// a file anywhere; a tie goes to the shortest path, then alphabetical. Case is ignored.
pub struct Resolver {
    /// Lowercased path without `.md` → candidates, best first. Keyed by every path
    /// suffix that starts at a folder boundary, so `deep/Note` finds `z/deep/Note.md`.
    by_suffix: HashMap<String, Vec<String>>,
}

impl Resolver {
    pub fn new(paths: &[String]) -> Resolver {
        let mut by_suffix: HashMap<String, Vec<String>> = HashMap::new();
        for p in paths {
            let key = p[..p.len() - 3].to_lowercase();
            let mut suffix = key.as_str();
            loop {
                by_suffix.entry(suffix.to_string()).or_default().push(p.clone());
                match suffix.split_once('/') {
                    Some((_, rest)) => suffix = rest,
                    None => break,
                }
            }
        }
        for list in by_suffix.values_mut() {
            list.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        }
        Resolver { by_suffix }
    }

    pub fn resolve(&self, target: &str) -> Option<&str> {
        let t = target.trim().trim_start_matches('/').to_lowercase();
        let t = t.strip_suffix(".md").unwrap_or(&t);
        self.by_suffix.get(t)?.first().map(String::as_str)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VaultNote {
    pub path: String,
    pub title: String,
    /// The text without its YAML header.
    pub body: String,
    pub boards: Vec<String>,
    /// Each `[[target]]` in the body → the note it resolves to, or `None`.
    pub links: BTreeMap<String, Option<String>>,
}

/// Where a note path that came from the interface really is. A trust boundary: only a
/// relative `.md` path without `..` that stays inside the vault once symlinks resolve.
pub fn note_path(root: &Path, rel: &str) -> Result<PathBuf> {
    let refuse = || Error::Rule(format!("caminho de nota inválido: {rel}"));
    let p = Path::new(rel);
    if !rel.to_lowercase().ends_with(".md") || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(refuse());
    }
    let base = root.canonicalize().at(root)?;
    let full = match base.join(p).canonicalize() {
        Ok(full) => full,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Error::NotFound(rel.to_string())),
        Err(e) => return Err(e).at(&base.join(p)),
    };
    if !full.starts_with(&base) {
        return Err(refuse());
    }
    Ok(full)
}

pub fn read_note(root: &Path, rel: &str) -> Result<VaultNote> {
    let doc = Doc::parse(&read_lossy(&note_path(root, rel)?)?);
    let resolver = Resolver::new(&note_paths(root)?);
    let links = link_targets(doc.body())
        .into_iter()
        .map(|t| {
            let to = resolver.resolve(&t).map(String::from);
            (t, to)
        })
        .collect();
    Ok(VaultNote {
        path: rel.to_string(),
        title: title_of(rel),
        body: doc.body().to_string(),
        boards: boards_of(&doc),
        links,
    })
}

/// The vault Obsidian has open, from its `obsidian.json`; else the most recently used.
/// Only folders that exist count.
pub fn detect(obsidian_json: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(obsidian_json).ok()?;
    v.get("vaults")?
        .as_object()?
        .values()
        .filter_map(|e| {
            let path = PathBuf::from(e.get("path")?.as_str()?);
            let open = e.get("open").and_then(|o| o.as_bool()).unwrap_or(false);
            let ts = e.get("ts").and_then(|t| t.as_i64()).unwrap_or(0);
            path.is_dir().then_some((open, ts, path))
        })
        .max_by_key(|(open, ts, _)| (*open, *ts))
        .map(|(_, _, path)| path)
}

/// `obsidian.json` for the native, snap and flatpak installs, in that order.
pub fn obsidian_json_paths() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    vec![
        config.join("obsidian/obsidian.json"),
        home.join("snap/obsidian/current/.config/obsidian/obsidian.json"),
        home.join(".var/app/md.obsidian.Obsidian/config/obsidian/obsidian.json"),
    ]
}

/// Opens `abs` in Obsidian through its URI scheme.
pub fn obsidian_uri(abs: &Path) -> String {
    let mut out = String::from("obsidian://open?path=");
    for b in abs.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn vault(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in files {
            let p = dir.path().join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        dir
    }

    fn titles(ix: &VaultIndex) -> Vec<&str> {
        ix.notes.iter().map(|n| n.path.as_str()).collect()
    }

    fn edges(ix: &VaultIndex) -> Vec<(&str, &str)> {
        ix.links
            .iter()
            .map(|&(a, b)| (ix.notes[a].title.as_str(), ix.notes[b].title.as_str()))
            .collect()
    }

    #[test]
    fn skips_hidden_dirs() {
        let v = vault(&[
            ("a.md", ""),
            (".obsidian/x.md", ""),
            (".git/y.md", ""),
            ("sub/b.md", ""),
            ("sub/c.txt", ""),
        ]);
        let ix = scan(v.path()).unwrap();
        assert_eq!(titles(&ix), ["a.md", "sub/b.md"]);
        assert_eq!(ix.notes[1].folder, "sub");
        assert_eq!(ix.notes[0].folder, "");
        assert!(!ix.truncated);
    }

    #[test]
    fn invalid_header_still_listed() {
        let v = vault(&[
            ("bad.md", "---\npauta_quadro: [unclosed\n---\n[[good]]\n"),
            ("good.md", ""),
        ]);
        let ix = scan(v.path()).unwrap();
        assert_eq!(titles(&ix), ["bad.md", "good.md"]);
        assert!(ix.notes[0].boards.is_empty());
        assert_eq!(edges(&ix), [("bad", "good")]);
    }

    #[test]
    fn pauta_quadro_text_and_list() {
        let v = vault(&[
            ("one.md", "---\npauta_quadro: crisol\n---\n"),
            ("two.md", "---\npauta_quadro: [abstract-tex, tcc2, abstract-tex]\n---\n"),
            ("none.md", "---\npauta_quadro: null\n---\n"),
        ]);
        let ix = scan(v.path()).unwrap();
        let boards: Vec<_> = ix.notes.iter().map(|n| (n.title.as_str(), n.boards.clone())).collect();
        assert_eq!(
            boards,
            [
                ("none", vec![]),
                ("one", vec!["crisol".to_string()]),
                ("two", vec!["abstract-tex".to_string(), "tcc2".to_string()])
            ]
        );
    }

    #[test]
    fn links_alias_heading_block_embed() {
        let body = "See [[Alpha|the alpha]], [[Beta#Part]], [[Gamma^abc]] and ![[Delta]]. [[#self]] [[ ]]";
        assert_eq!(link_targets(body), ["Alpha", "Beta", "Gamma", "Delta"]);
    }

    #[test]
    fn links_ignore_code() {
        let body = "```\n[[InFence]]\n```\n`[[Inline]]` and [[Real]]\n~~~md\n[[Tilde]]\n~~~\n";
        assert_eq!(link_targets(body), ["Real"]);
    }

    #[test]
    fn links_alias_escaped_in_tables() {
        assert_eq!(link_targets("| [[Alpha\\|a]] | [[Beta \\|b]] |"), ["Alpha", "Beta"]);
    }

    #[test]
    fn fences_close_like_markdown() {
        // A longer fence holds a shorter one, and a line with an info string never closes.
        let body = "````md\n```js\n[[Inner]]\n```\n````\n[[After]]\n```\n[[Code]]\n```js\n[[StillCode]]\n```\n[[Real]]";
        assert_eq!(link_targets(body), ["After", "Real"]);
    }

    #[test]
    fn no_self_or_duplicate_edges() {
        let v = vault(&[
            ("a.md", "[[a]] [[b]] [[b]]"),
            ("b.md", "[[a]]"),
            ("c.md", "[[missing]]"),
        ]);
        let ix = scan(v.path()).unwrap();
        assert_eq!(edges(&ix), [("a", "b")]);
    }

    #[test]
    fn resolve_by_path_then_name_shortest() {
        let paths: Vec<String> = [
            "z/deep/Note.md",
            "Note.md",
            "x/Note.md",
            "projetos/Pauta.md",
            "b/Same.md",
            "a/Same.md",
        ]
        .map(String::from)
        .to_vec();
        let r = Resolver::new(&paths);
        assert_eq!(r.resolve("Note"), Some("Note.md"));
        assert_eq!(r.resolve("x/Note"), Some("x/Note.md"));
        assert_eq!(r.resolve("deep/Note.md"), Some("z/deep/Note.md"));
        assert_eq!(r.resolve("Same"), Some("a/Same.md"));
        assert_eq!(r.resolve("Pauta"), Some("projetos/Pauta.md"));
        assert_eq!(r.resolve("Nope"), None);
        assert_eq!(r.resolve("image.png"), None);
    }

    #[test]
    fn resolve_case_insensitive() {
        let r = Resolver::new(&["projetos/Abstract Tex.md".to_string()]);
        assert_eq!(r.resolve("abstract tex"), Some("projetos/Abstract Tex.md"));
        assert_eq!(r.resolve("PROJETOS/abstract tex.MD"), Some("projetos/Abstract Tex.md"));
    }

    #[test]
    fn rejects_parent_absolute_non_md() {
        let v = vault(&[("a.md", ""), ("b.txt", "")]);
        for bad in ["../a.md", "sub/../../a.md", "/etc/passwd.md", "b.txt", "", "missing.md"] {
            assert!(note_path(v.path(), bad).is_err(), "{bad} was accepted");
        }
        assert!(note_path(v.path(), "a.md").is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape() {
        let outside = vault(&[("secret.md", "x")]);
        let v = vault(&[("a.md", "")]);
        std::os::unix::fs::symlink(outside.path().join("secret.md"), v.path().join("link.md")).unwrap();
        std::os::unix::fs::symlink(outside.path(), v.path().join("dir")).unwrap();
        assert!(matches!(note_path(v.path(), "link.md"), Err(crate::Error::Rule(_))));
        assert!(note_path(v.path(), "dir/secret.md").is_err());
    }

    #[test]
    fn read_note_strips_header_and_maps_links() {
        let v = vault(&[
            (
                "projetos/Pauta.md",
                "---\npauta_quadro: pauta\n---\n# Pauta\n[[Other|x]] [[Gone]]\n",
            ),
            ("Other.md", ""),
        ]);
        let n = read_note(v.path(), "projetos/Pauta.md").unwrap();
        assert_eq!(n.title, "Pauta");
        assert_eq!(n.body, "# Pauta\n[[Other|x]] [[Gone]]\n");
        assert_eq!(n.boards, ["pauta"]);
        assert_eq!(n.links.get("Other"), Some(&Some("Other.md".to_string())));
        assert_eq!(n.links.get("Gone"), Some(&None));
    }

    #[test]
    fn detect_prefers_open_then_latest_existing() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let (a, b) = (a.path().display(), b.path().display());
        let open = format!(r#"{{"vaults":{{"1":{{"path":"{a}","ts":1}},"2":{{"path":"{b}","ts":2,"open":true}}}}}}"#);
        assert_eq!(detect(&open).unwrap().display().to_string(), b.to_string());
        let latest = format!(
            r#"{{"vaults":{{"1":{{"path":"{a}","ts":5}},"2":{{"path":"{b}","ts":2}},"3":{{"path":"/nope/x","ts":9,"open":true}}}}}}"#
        );
        assert_eq!(detect(&latest).unwrap().display().to_string(), a.to_string());
        assert_eq!(detect("not json"), None);
        assert_eq!(detect(r#"{"vaults":{}}"#), None);
    }

    #[test]
    fn uri_percent_encodes() {
        assert_eq!(
            obsidian_uri(Path::new("/a b/ç.md")),
            "obsidian://open?path=%2Fa%20b%2F%C3%A7.md"
        );
    }
}
