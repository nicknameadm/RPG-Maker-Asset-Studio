mod commands;
mod engine;
mod model;
mod pools;
mod processing;
mod scheduler;
mod sources;
mod worker;

#[cfg(test)]
mod tests;

use model::AppState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::add_sources,
            commands::start_queue,
            commands::pause_queue,
            commands::resume_queue,
            commands::cancel_queue,
            commands::set_output_path,
            commands::set_default_output_path,
            commands::update_queue_settings,
            commands::update_queue_key,
            commands::get_queue_key,
            commands::retry_failed,
            commands::remove_queue,
            commands::clear_queues,
            commands::global_pause,
            commands::global_resume,
            commands::global_start,
            commands::detect_key
        ])
        .run(tauri::generate_context!())
        .expect("运行 Tauri 应用失败");
}
