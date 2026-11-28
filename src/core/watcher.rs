use crate::models::PageFormat;
use notify::event::{CreateKind, ModifyKind, RemoveKind};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;

pub struct ProjectWatcher {
    _watcher: RecommendedWatcher,
}

impl ProjectWatcher {
    pub fn start<F>(root: &Path, on_change: F) -> Option<Self>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let Ok(event) = res else {
                on_change();
                return;
            };
            if Self::is_relevant(&event) {
                on_change();
            }
        })
        .map_err(|e| {
            log::error!("Could not create watcher for {}: {e}", root.display());
            e
        })
        .ok()?;

        if let Err(e) = watcher.watch(root, RecursiveMode::Recursive) {
            log::error!("Could not start watcher for {}: {e}", root.display());
            return None;
        }

        Some(Self { _watcher: watcher })
    }

    pub fn is_relevant(event: &Event) -> bool {
        let structural = matches!(
            event.kind,
            EventKind::Create(CreateKind::File | CreateKind::Folder | CreateKind::Any)
                | EventKind::Remove(RemoveKind::File | RemoveKind::Folder | RemoveKind::Any)
                | EventKind::Modify(ModifyKind::Name(_))
        );
        if !structural {
            return false;
        }
        event.paths.iter().any(|p| Self::is_relevant_path(p))
    }

    pub fn is_relevant_path(path: &Path) -> bool {
        for component in path.components() {
            let name = component.as_os_str().to_string_lossy();
            if PageFormat::is_hidden_name(&name) {
                return false;
            }
        }
        if !path.is_dir()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && PageFormat::is_temporary_download_name(name)
        {
            return false;
        }
        true
    }
}
