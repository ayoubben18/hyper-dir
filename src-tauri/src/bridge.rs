//! The only `tauri_specta::Builder`: every feature module's commands and events are
//! listed here once, and the TypeScript bindings are generated from this list.

use tauri::Wry;
use tauri_specta::{Builder, ErrorHandlingMode, collect_commands, collect_events};

use crate::{
    always_on, external, file_diff, git_status, integrations, menu, registry, search, settings,
    themes, window_view, worktree_files, worktree_watch,
};

#[cfg(any(test, debug_assertions))]
pub const BINDINGS_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/core/bindings.ts");

pub fn builder() -> Builder<Wry> {
    Builder::<Wry>::new()
        .error_handling(ErrorHandlingMode::Result)
        .constant("MOST_SPLITS", window_view::MOST_SPLITS)
        .commands(collect_commands![
            settings::settings_get,
            settings::settings_update,
            themes::themes_get,
            themes::theme_create_from_current,
            themes::themes_open_folder,
            registry::registry_get,
            registry::registry_pick_folder,
            registry::registry_inspect,
            registry::registry_add,
            registry::registry_remove,
            registry::registry_refresh,
            registry::registry_group_create,
            registry::registry_group_rename,
            registry::registry_group_delete,
            registry::registry_move_project,
            registry::registry_move_group,
            worktree_files::folder_list,
            worktree_files::file_read,
            worktree_files::files_exist,
            worktree_files::file_reveal,
            external::external_open,
            external::worktree_open_terminal,
            git_status::git_status_get,
            git_status::git_status_refresh,
            git_status::git_commit_get,
            file_diff::file_diff_get,
            window_view::window_view_get,
            window_view::window_view_expand,
            window_view::window_view_open,
            window_view::window_view_keep,
            window_view::window_view_close_tab,
            window_view::window_view_close_tabs,
            window_view::window_view_split,
            window_view::window_view_close_split,
            window_view::window_view_focus,
            window_view::window_view_scrolled,
            window_view::window_view_set_mode,
            window_view::window_view_split_view,
            window_view::window_view_git,
            window_view::window_view_hide,
            window_view::window_view_show,
            window_view::window_view_adopt,
            window_view::window_view_set_search,
            window_view::window_view_go,
            window_view::window_view_pin,
            window_view::window_view_open_group,
            window_view::window_open,
            window_view::window_focus,
            window_view::windows_get,
            search::search_results,
            search::search_in_lines,
            integrations::integrations_get,
            integrations::integrations_install,
            integrations::integrations_uninstall,
            always_on::always_on_get,
            always_on::app_hide,
        ])
        .events(collect_events![
            settings::SettingsChanged,
            themes::ThemesChanged,
            registry::RegistryChanged,
            worktree_watch::WorktreeChanged,
            git_status::GitStatusChanged,
            window_view::WindowViewChanged,
            window_view::WindowsChanged,
            menu::MenuRequested,
            search::SearchPatch,
            integrations::IntegrationsChanged,
            always_on::AlwaysOnChanged,
        ])
}

#[cfg(any(test, debug_assertions))]
pub fn export(builder: &Builder<Wry>, path: &str) -> Result<(), specta_typescript::Error> {
    builder.export(specta_typescript::Typescript::default(), path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `UPDATE_BINDINGS=1 cargo test bindings` (or `pnpm bindings`) rewrites the file instead.
    #[test]
    fn committed_bindings_are_current() {
        if std::env::var_os("UPDATE_BINDINGS").is_some() {
            export(&builder(), BINDINGS_PATH).unwrap();
            return;
        }
        let fresh =
            std::env::temp_dir().join(format!("hyper-dir-bindings-{}.ts", std::process::id()));
        export(&builder(), fresh.to_str().unwrap()).unwrap();
        let generated = std::fs::read_to_string(&fresh).unwrap();
        std::fs::remove_file(&fresh).ok();
        let committed = std::fs::read_to_string(BINDINGS_PATH).unwrap_or_default();
        assert!(
            generated == committed,
            "src/core/bindings.ts is stale: run `pnpm bindings`"
        );
    }
}
