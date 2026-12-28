mod agent;
mod audio;
mod character;
mod memory;
mod paths;
mod sessions;
mod settings;
mod speech;
mod stt;
mod tts;
mod voice;

use settings::Settings;
use std::sync::Arc;
use tauri::window::Color;
use tauri::{
    AppHandle, LogicalSize, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use voice::{Shared, VoiceControl};

pub fn run() {
    let app_paths = paths::Paths::new();
    if let Err(err) = app_paths.ensure() {
        eprintln!("設定フォルダを作れません: {err}");
    }
    paths::cleanup_temp(&app_paths.temp);
    sessions::cleanup(&app_paths);
    let shared = Arc::new(Shared {
        settings: std::sync::Mutex::new(settings::load(&app_paths.settings)),
        memory: std::sync::Mutex::new(memory::load(&app_paths.memory)),
        session: std::sync::Mutex::new(speech::Session::default()),
        voice: std::sync::Mutex::new(VoiceControl::default()),
        stt: std::sync::Mutex::new(stt::Stt::default()),
        model: std::sync::Mutex::new(None),
        paths: app_paths,
    });

    tauri::Builder::default()
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            buddy_state,
            toggle_talk,
            open_settings,
            get_settings,
            character_dir_error,
            save_settings,
            character_images,
            list_memory,
            add_memory,
            delete_memory,
            pick_character_dir
        ])
        .setup(|app| {
            let shared = app.state::<Arc<Shared>>().inner().clone();
            apply_window(app.handle(), &shared.settings.lock().expect("settings"));
            if let Some(window) = app.get_webview_window("character") {
                let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));
            }
            let handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let result = shared.stt.lock().expect("stt").ensure(&shared.paths, None);
                if let Err(err) = result {
                    eprintln!("{err}");
                    let mut voice = shared.voice.lock().expect("voice");
                    if voice.phase == voice::Phase::Idle && voice.caption.is_empty() {
                        voice.caption = err.clone();
                        voice.seq = voice.seq.wrapping_add(1);
                        let seq = voice.seq;
                        drop(voice);
                        voice::emit(&handle, voice::Phase::Idle, &err, seq);
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("desktop-llm-buddy を起動できません")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                voice::shutdown(app.state::<Arc<Shared>>().inner());
            }
        });
}

fn apply_window(app: &AppHandle, settings: &Settings) {
    let settings_open = app.get_webview_window("settings").is_some();
    set_character_window(app, settings, settings.always_on_top && !settings_open);
}

fn set_character_window(app: &AppHandle, settings: &Settings, always_on_top: bool) {
    let Some(window) = app.get_webview_window("character") else {
        return;
    };
    let _ = window.set_always_on_top(always_on_top);
    let _ = window.set_size(LogicalSize::new(
        320.0 * f64::from(settings.scale),
        460.0 * f64::from(settings.scale),
    ));
}

#[tauri::command]
fn buddy_state(state: State<Arc<Shared>>) -> voice::BuddyView {
    voice::current_view(state.inner())
}

#[tauri::command]
fn toggle_talk(app: AppHandle, state: State<Arc<Shared>>) {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || voice::toggle(&app, &shared));
}

#[tauri::command]
async fn open_settings(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("character") {
        let _ = window.set_always_on_top(false);
    }
    if let Some(window) = app.get_webview_window("settings") {
        return show_settings(&window);
    }
    let window = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("settings.html".into()))
        .title("設定")
        .inner_size(440.0, 720.0)
        .min_inner_size(360.0, 520.0)
        .resizable(true)
        .decorations(true)
        .closable(true)
        .transparent(false)
        .shadow(true)
        .always_on_top(true)
        .focused(true)
        .center()
        .background_color(Color(246, 243, 238, 255))
        .build()
        .map_err(|err| {
            restore_character_layer(&app);
            err.to_string()
        })?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            restore_character_layer(&handle);
        }
    });
    show_settings(&window)
}

fn show_settings(window: &WebviewWindow) -> Result<(), String> {
    let _ = window.set_always_on_top(true);
    let _ = window.unminimize();
    let _ = window.show();
    window.set_focus().map_err(|err| err.to_string())
}

fn restore_character_layer(app: &AppHandle) {
    let Some(shared) = app.try_state::<Arc<Shared>>() else {
        return;
    };
    let settings = shared.settings.lock().expect("settings");
    set_character_window(app, &settings, settings.always_on_top);
}

#[tauri::command]
fn get_settings(state: State<Arc<Shared>>) -> Settings {
    state.settings.lock().expect("settings").clone()
}

#[tauri::command]
async fn character_dir_error(state: State<'_, Arc<Shared>>) -> Result<Option<String>, String> {
    let Some(dir) = state.settings.lock().expect("settings").character_dir.clone() else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        character::validate_character_dir(std::path::Path::new(&dir)).err()
    })
    .await
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn save_settings(app: AppHandle, state: State<'_, Arc<Shared>>, settings: Settings) -> Result<Settings, String> {
    let shared = state.inner().clone();
    let settings = tauri::async_runtime::spawn_blocking(move || {
        let kept = shared.settings.lock().expect("settings").character_dir.clone();
        let settings = settings.sanitized_keeping(kept.as_deref())?;
        settings::save(&shared.paths.settings, &settings)?;
        Ok::<Settings, String>(settings)
    })
    .await
    .map_err(|err| err.to_string())??;
    apply_saved(&app, state.inner(), &settings);
    Ok(settings)
}

#[tauri::command]
async fn character_images(state: State<'_, Arc<Shared>>) -> Result<character::CharacterImages, String> {
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || voice::current_images(&shared))
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn list_memory(state: State<Arc<Shared>>) -> Vec<String> {
    state.memory.lock().expect("memory").facts.clone()
}

#[tauri::command]
fn add_memory(state: State<Arc<Shared>>, fact: String) -> Result<Vec<String>, String> {
    let mut memory = state.memory.lock().expect("memory");
    memory.add(fact, &state.paths.memory)?;
    Ok(memory.facts.clone())
}

#[tauri::command]
fn delete_memory(state: State<Arc<Shared>>, index: usize, fact: String) -> Result<Vec<String>, String> {
    let mut memory = state.memory.lock().expect("memory");
    memory.delete(index, &fact, &state.paths.memory)?;
    Ok(memory.facts.clone())
}

#[tauri::command]
async fn pick_character_dir(app: AppHandle, state: State<'_, Arc<Shared>>) -> Result<Option<Settings>, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("立ち絵フォルダ")
            .pick_folder()
    })
    .await
    .map_err(|err| err.to_string())?;
    let Some(path) = picked else {
        return Ok(None);
    };
    let mut settings = state.settings.lock().expect("settings").clone();
    settings.character_dir = Some(path.to_string_lossy().into_owned());
    commit_settings(&app, state.inner(), settings).map(Some)
}

fn commit_settings(app: &AppHandle, state: &Shared, settings: Settings) -> Result<Settings, String> {
    let settings = settings.sanitized()?;
    settings::save(&state.paths.settings, &settings)?;
    apply_saved(app, state, &settings);
    Ok(settings)
}

fn apply_saved(app: &AppHandle, state: &Shared, settings: &Settings) {
    apply_window(app, settings);
    *state.settings.lock().expect("settings") = settings.clone();
    voice::publish_images(app);
}
