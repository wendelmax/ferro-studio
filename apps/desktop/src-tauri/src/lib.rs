//! Ponte entre a janela e o núcleo (`ferro-service`).
//!
//! Comandos chamados pelo frontend:
//!
//! | comando                  | o que faz                                          |
//! |--------------------------|----------------------------------------------------|
//! | `inspect_ferro_rs`       | diagnósticos e símbolos de `.fer`                  |
//! | `debug_ferro_rs`         | compila e executa `.fer` na VM; devolve o id       |
//! | `send_input`             | responde a um `leia`                               |
//! | `stop`                   | interrompe a execução                              |
//! | `debug_*`                | pausa, continua, passos e pontos de parada         |
//! | `read_file`              | lê `.fer`, `.rs` ou `.json` em UTF-8               |
//! | `write_file`             | grava `.fer` ou `.rs` em UTF-8                     |
//!
//! Eventos emitidos durante uma execução (todos com `id`):
//! `run:output` (`text`), `run:clear`, `run:input` (`expected`),
//! `run:paused` (`info`) e `run:finished` (`outcome`).

mod alerts;
mod biblioteca;
mod commands;
mod executables;
mod graphics;
mod installers;
mod learning_store;
mod open_files;
mod screen_app;
mod screen_live;
mod screen_window;
mod updates;
mod workspace;

use commands::files::decode_text;
use commands::run::Runs;
#[cfg(test)]
use commands::run::{check_ferro_rust_context, game_project_of};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run_app() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::run::Runs::default())
        .manage(workspace::WorkspaceSession::default())
        .manage(screen_live::LiveScreens::default())
        .manage(open_files::PendingFiles::from_args())
        .invoke_handler(tauri::generate_handler![
            commands::editor::inspect_ferro_rs,
            commands::editor::inspect_markup,
            commands::editor::inspect_code_behind,
            commands::editor::format_markup,
            commands::design::design_tree,
            commands::design::design_accessibility_audit,
            commands::design::edit_scene,
            commands::design::edit_design,
            commands::design::design_schema,
            commands::design::desktop_example_projects,
            commands::design::screen_data_fields,
            commands::design::screen_event_references,
            commands::design::screen_event_handler_at,
            commands::run::rust_toolchain_available,
            commands::run::run_ferro_rs,
            commands::run::register_rust_source_run,
            commands::run::cargo_test_project,
            commands::run::register_ferro_rs_run,
            commands::run::cargo_toolchain_available,
            commands::run::programa_run_cargo,
            commands::editor::format_ferro_rs,
            commands::editor::preview_refactor_ferro_rs,
            commands::editor::format_code_behind,
            commands::learning::ferro_example_catalog,
            commands::learning::ferro_exercise_catalog,
            commands::learning::check_ferro_exercise,
            commands::learning::inspect_ferro_exercise,
            commands::editor::rename_target_ferro_rs,
            commands::editor::rename_symbol_ferro_rs,
            commands::editor::resolve_symbol_ferro_rs,
            commands::learning::open_project_page,
            updates::check_updates,
            alerts::project_alerts,
            commands::run::debug_ferro_rs,
            commands::run::send_input,
            commands::run::stop,
            commands::run::debug_pause,
            commands::run::debug_continue,
            commands::run::debug_step_over,
            commands::run::debug_step_into,
            commands::run::debug_step_out,
            commands::run::debug_set_breakpoints,
            biblioteca::library_items,
            biblioteca::library_add,
            biblioteca::library_import_files,
            screen_window::screen_run_start,
            screen_live::screen_live_start,
            screen_live::screen_live_dispatch,
            screen_live::screen_live_open,
            screen_live::screen_live_close,
            screen_live::screen_live_stop,
            screen_window::screen_export_cargo,
            screen_window::programa_export_cargo,
            commands::files::read_file,
            open_files::pending_files,
            commands::files::write_file,
            workspace::workspace_open,
            workspace::workspace_open_project,
            workspace::workspace_open_programa,
            workspace::programa::workspace_programa_info,
            workspace::programa::workspace_add_reference,
            workspace::programa::library_add_to_programa,
            workspace::programa::library_import_files_to_programa,
            workspace::programa::workspace_remove_reference,
            workspace::programa::workspace_set_initial,
            workspace::programa::workspace_close_project,
            workspace::programa::workspace_show_project,
            workspace::programa::workspace_inspect_programa,
            workspace::programa::programa_run_start,
            workspace::workspace_open_recent,
            workspace::workspace_root_path,
            workspace::workspace_create_desktop_project,
            workspace::workspace_create_screen,
            workspace::workspace_convert_screen,
            workspace::workspace_rename_screen,
            workspace::workspace_add_permission,
            workspace::workspace_permission_target,
            workspace::workspace_refresh,
            workspace::workspace_cargo_project_available,
            workspace::workspace_read_file,
            workspace::workspace_image_data_url,
            workspace::workspace_write_file,
            workspace::workspace_create_file,
            workspace::workspace_restore,
            workspace::workspace_close,
            workspace::workspace_rename_file,
            workspace::workspace_delete_file,
            workspace::workspace_export,
            workspace::export_cargo_project,
            workspace::export_game_cargo,
            workspace::export_game_web,
            executables::executable_targets,
            executables::build_executable,
            executables::release_program,
            executables::executable_project_info,
            executables::reveal_folder,
            installers::create_installers,
            learning_store::learning_progress_load,
            learning_store::learning_progress_save
        ])
        .build(tauri::generate_context!())
        .expect("erro ao iniciar a IDE")
        .run(open_files::application_event);
}
