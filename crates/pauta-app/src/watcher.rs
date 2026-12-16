//! Reloads when files change outside the app (an editor, git, the MCP server, Obsidian).

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use notify::{RecursiveMode, Watcher};
use tauri::AppHandle;

/// Events are grouped for this long before reloading (section 14.3).
const DEBOUNCE: Duration = Duration::from_millis(300);

fn relevant(event: &notify::Event, root: &Path) -> bool {
    use notify::EventKind::*;
    matches!(event.kind, Create(_) | Modify(_) | Remove(_))
        && event.paths.iter().any(|p| {
            // Hidden folders hold state, not data: `.pauta`, `.git`, `.trash`, and
            // `.obsidian`, which Obsidian rewrites on every click.
            let hidden = p
                .strip_prefix(root)
                .unwrap_or(p)
                .components()
                .any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
            // Editors' temp files don't change the data either.
            !hidden
                && !p.file_name().is_some_and(|n| {
                    let n = n.to_string_lossy();
                    n.ends_with(".tmp") || n.ends_with('~') || n.ends_with(".swp")
                })
        })
}

/// Calls `on_change` once a burst of changes under `root` settles.
pub fn watch(app: AppHandle, root: &Path, on_change: fn(&AppHandle)) -> Option<notify::RecommendedWatcher> {
    let (tx, rx) = mpsc::channel::<()>();
    let base = root.to_path_buf();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res
            && relevant(&ev, &base)
        {
            let _ = tx.send(());
        }
    })
    .map_err(|e| eprintln!("observador de arquivos indisponível: {e}"))
    .ok()?;
    if let Err(e) = watcher.watch(root, RecursiveMode::Recursive) {
        eprintln!("não foi possível observar {}: {e}", root.display());
        return None;
    }
    std::thread::spawn(move || {
        // Ends when the watcher (and with it `tx`) is dropped.
        while rx.recv().is_ok() {
            while rx.recv_timeout(DEBOUNCE).is_ok() {}
            on_change(&app);
        }
    });
    Some(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{EventKind, ModifyKind};

    fn changed(p: &str) -> notify::Event {
        notify::Event::new(EventKind::Modify(ModifyKind::Any)).add_path(p.into())
    }

    #[test]
    fn hidden_folders_inside_the_root_are_ignored() {
        // The vault itself lives under a hidden folder; only what is inside it counts.
        let root = Path::new("/home/a/.hermes/vault");
        assert!(relevant(&changed("/home/a/.hermes/vault/projetos/Pauta.md"), root));
        assert!(!relevant(
            &changed("/home/a/.hermes/vault/.obsidian/workspace.json"),
            root
        ));
        assert!(!relevant(&changed("/home/a/.hermes/vault/.git/index"), root));
        assert!(!relevant(&changed("/home/a/.hermes/vault/nota.md~"), root));
    }
}
