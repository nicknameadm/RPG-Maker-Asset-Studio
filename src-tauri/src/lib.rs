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
use tauri::{Manager, Theme};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            let window = app
                .get_webview_window("main")
                .expect("找不到主窗口");
            let background = match window.theme().unwrap_or(Theme::Light) {
                Theme::Dark => "#0b0e15",
                _ => "#eef1f7",
            };
            window
                .set_background_color(Some(background.parse().expect("窗口背景色无效")))
                .expect("设置窗口背景色失败");
            window.show().expect("显示主窗口失败");
            Ok(())
        })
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
