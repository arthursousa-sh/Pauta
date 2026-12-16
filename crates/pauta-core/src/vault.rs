//! Read-only view of an Obsidian vault: its notes, the `[[links]]` between them and
//! the Pauta boards each note names in `pauta_quadro` (ADR 0011). Nothing here writes.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use serde::Serialize;

use crate::Result;
use crate::error::IoContext;
use crate::fields::get_list;
use crate::frontmatter::Doc;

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

fn boards_of(doc: &Doc) -> Vec<String> {
    doc.fields().map(|m| get_list(&m, "pauta_quadro")).unwrap_or_default()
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
    let mut fence: Option<&str> = None;
    for line in body.lines() {
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));
        match (fence, marker) {
            (None, Some(m)) => {
                fence = Some(m);
                continue;
            }
            (Some(f), Some(m)) if f == m => {
                fence = None;
                continue;
            }
            (Some(_), _) => continue,
            _ => {}
        }
        // Even segments between backticks are outside inline code.
        for text in line.split('`').step_by(2) {
            let mut rest = text;
            while let Some(start) = rest.find("[[") {
                let after = &rest[start + 2..];
                let Some(end) = after.find("]]") else { break };
                let inner = &after[..end];
                let target = inner.split(['|', '#', '^']).next().unwrap_or("").trim();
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
        ix.links.iter().map(|&(a, b)| (ix.notes[a].title.as_str(), ix.notes[b].title.as_str())).collect()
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
        let v = vault(&[("bad.md", "---\npauta_quadro: [unclosed\n---\n[[good]]\n"), ("good.md", "")]);
        let ix = scan(v.path()).unwrap();
        assert_eq!(titles(&ix), ["bad.md", "good.md"]);
        assert!(ix.notes[0].boards.is_empty());
        assert_eq!(edges(&ix), [("bad", "good")]);
    }

    #[test]
    fn pauta_quadro_text_and_list() {
        let v = vault(&[
            ("one.md", "---\npauta_quadro: crisol\n---\n"),
            ("two.md", "---\npauta_quadro: [abstract-tex, tcc2]\n---\n"),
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
    fn no_self_or_duplicate_edges() {
        let v = vault(&[("a.md", "[[a]] [[b]] [[b]]"), ("b.md", "[[a]]"), ("c.md", "[[missing]]")]);
        let ix = scan(v.path()).unwrap();
        assert_eq!(edges(&ix), [("a", "b")]);
    }

    #[test]
    fn resolve_by_path_then_name_shortest() {
        let paths: Vec<String> = ["z/deep/Note.md", "Note.md", "x/Note.md", "projetos/Pauta.md", "b/Same.md", "a/Same.md"]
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
}
