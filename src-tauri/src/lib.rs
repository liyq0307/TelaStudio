pub mod commands;
pub mod config;
pub mod download;
pub mod examples;
pub mod installer;
pub mod jobs;
pub mod manager;
pub mod profiles;
pub mod state;
pub mod types;

use config::{load_settings, save_settings, StudioPaths};
use manager::Manager;
use state::{AppState, JobStore};
use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};
use tauri::Manager as _;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let app_data_dir = app.path().app_data_dir()?;
            let _ = std::fs::create_dir_all(&config_dir);
            let _ = std::fs::create_dir_all(&app_data_dir);
            let settings = load_settings(&config_dir);
            let paths = StudioPaths::resolve(&settings, &app_data_dir);
            let _ = paths.ensure_dirs();
            let _ = save_settings(&config_dir, &settings);
            let manager = Arc::new(Manager::new(settings.clone(), paths.clone()));
            let history_path = app_data_dir.join("history.json");
            let history = jobs::load_history(&history_path);
            let state = Arc::new(AppState {
                manager,
                settings: StdMutex::new(settings),
                paths: StdMutex::new(paths.clone()),
                config_dir,
                app_data_dir,
                store: StdMutex::new(JobStore {
                    active: HashMap::new(),
                    history,
                }),
                history_path,
                download: Arc::new(Default::default()),
                install_busy: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                quantize_running: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                gpu_cache: StdMutex::new((0, None)),
            });
            let scope = app.asset_protocol_scope();
            let _ = scope.allow_directory(&paths.outputs, true);
            if paths.examples.is_dir() {
                let _ = scope.allow_directory(&paths.examples, true);
            }
            let _ = scope.allow_directory(&paths.models, true);
            app.manage(state);
            if let Some(win) = app.get_webview_window("main") {
                // Fit the default window into the current monitor's work area.
                if let Ok(Some(mon)) = win.current_monitor() {
                    let sf = mon.scale_factor();
                    let area = mon.work_area();
                    let avail_w = area.size.width as f64 / sf - 48.0;
                    let avail_h = area.size.height as f64 / sf - 64.0;
                    let width = 1280.0_f64.min(avail_w.max(940.0));
                    let height = 820.0_f64.min(avail_h.max(600.0));
                    let _ = win.set_size(tauri::LogicalSize::new(width, height));
                    let _ = win.center();
                }
                let handle = app.handle().clone();
                win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { .. } = event {
                        if let Some(st) = handle.try_state::<Arc<AppState>>() {
                            st.manager.shutdown_now();
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_settings,
            commands::pick_directory,
            commands::pick_tela_exe,
            commands::pick_media,
            commands::allow_paths,
            commands::get_status,
            commands::list_gpus,
            commands::switch_profile,
            commands::stop_backends,
            commands::submit_video,
            commands::get_job,
            commands::list_active_jobs,
            commands::cancel_job,
            commands::list_history,
            commands::remove_history,
            commands::reveal_path,
            commands::export_video,
            commands::get_examples,
            commands::list_models,
            commands::start_download,
            commands::cancel_download,
            commands::get_download_state,
            commands::get_log_tail,
            commands::run_doctor,
            commands::list_refmods,
            commands::install_tela,
            commands::bake_refmod,
            commands::upscale_video,
            commands::generate_image,
            commands::list_quant_sources,
            commands::quantize_model,
        ])
        .build(tauri::generate_context!())
        .expect("error while building TELA Studio")
        .run(|app_handle, event| match event {
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit => {
                if let Some(st) = app_handle.try_state::<Arc<AppState>>() {
                    st.manager.shutdown_now();
                }
            }
            _ => {}
        });
}
