#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backups;
mod commands;
mod download;
mod error;
mod http;
mod junction;
mod launcher;
mod library;
mod lifecycle;
mod locale;
mod sandbox_config;
mod sandboxie;
mod sda;
mod settings;
mod shortcut;
mod steam_paths;
mod steam_process;
mod storage;
mod switcher;
mod updater;
mod vdf;
mod workspace;

fn main() {
    init_logging();

    // Headless launch mode: if invoked with `--launch=<login>` we run the
    // chosen account through the normal launcher pipeline and exit, without
    // showing any UI. This is what the desktop `.lnk` shortcuts created via
    // `create_account_shortcut` use.
    let args: Vec<String> = std::env::args().collect();
    if let Some(login) = args
        .iter()
        .find_map(|a| a.strip_prefix("--prepare-sandbox="))
    {
        let result = args
            .iter()
            .find_map(|a| a.strip_prefix("--steam-dir="))
            .ok_or_else(|| error::AppError::Config("Steam directory required".into()))
            .and_then(|dir| sandboxie::prepare_current_box(login, dir.into()));
        if let Err(e) = &result {
            eprintln!("{e}");
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }
    // One-shot elevated helper: writes the Sandboxie.ini section for a box and
    // exits. Spawned via UAC from `sandboxie::create_box_elevated` when the box
    // does not exist yet. It deliberately never starts Start.exe — an elevated
    // Start.exe hangs and is what made sandbox launches fail.
    if let Some(login) = args.iter().find_map(|a| a.strip_prefix("--create-box=")) {
        let login = login.to_string();
        let result = (|| -> error::AppResult<()> {
            let s = settings::load()?;
            let main = steam_paths::detect(s.main_steam_path_override.clone())?;
            let sb = sandboxie::detect();
            if !sb.installed {
                return Err(error::AppError::NotFound("Sandboxie not installed".into()));
            }
            sandboxie::ensure_box(&sb, &main, &login).map(|_| ())
        })();
        if let Err(e) = &result {
            eprintln!("create-box failed: {e}");
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }
    if args.iter().any(|a| a == "--cleanup-backups") {
        let result = settings::load()
            .and_then(|s| {
                s.workspace
                    .ok_or_else(|| error::AppError::Workspace("workspace not configured".into()))
            })
            .and_then(|ws| backups::maintain(&ws));
        match result {
            Ok(r) => println!("{}", serde_json::to_string(&r).unwrap()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(login) = args.iter().find_map(|a| a.strip_prefix("--launch=")) {
        let login = login.to_string();
        let res = headless_launch(&login);
        match res {
            Ok(_) => std::process::exit(0),
            Err(e) => {
                eprintln!("headless launch failed: {e}");
                std::process::exit(1);
            }
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Kick the background confirmation poller once the app is up.
            crate::sda::poller::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::detect_main_steam,
            commands::get_settings,
            commands::save_settings,
            commands::list_accounts,
            commands::add_account,
            commands::remove_account,
            commands::verify_account,
            commands::repair_account,
            commands::launch_shadow,
            commands::change_workspace,
            commands::set_workspace_initial,
            commands::set_main_steam_override,
            commands::cleanup_stale_junctions,
            commands::discover_steam_accounts,
            commands::import_discovered_accounts,
            commands::default_workspace,
            commands::detect_sandboxie,
            commands::install_sandboxie,
            commands::sandboxie_installer_source,
            commands::download_and_install_sandboxie,
            commands::list_running_games,
            commands::revert_last_switch,
            commands::close_window,
            commands::minimize_window,
            commands::start_drag,
            commands::set_account_favorite,
            commands::refresh_account_avatar,
            commands::list_running_sandboxes,
            commands::stop_sandbox,
            commands::list_account_games,
            commands::launch_game,
            commands::open_url,
            commands::create_account_shortcut,
            commands::auth_open_folder,
            commands::auth_status,
            commands::auth_session_state,
            commands::auth_import_mafile,
            commands::auth_export_mafile,
            commands::auth_remove,
            commands::auth_generate_code,
            commands::auth_sync_time,
            commands::auth_confirmations_list,
            commands::auth_confirmation_details,
            commands::auth_confirmations_respond,
            commands::auth_login_begin,
            commands::auth_login_cancel,
            commands::auth_password_forget,
            commands::auth_login_submit_code,
            commands::auth_login_poll,
            commands::auth_login_refresh,
            commands::auth_lock_status,
            commands::auth_unlock,
            commands::auth_lock,
            commands::auth_set_master_password,
            commands::auth_poller_configure,
            commands::auth_poller_poke,
            commands::auth_add_set_phone,
            commands::auth_add_check_email,
            commands::auth_add_send_sms,
            commands::auth_add_verify_phone,
            commands::auth_add_create,
            commands::auth_add_finalize,
            commands::auth_add_persist,
            commands::auth_add_cancel,
            commands::auth_add_resume,
            commands::recover_settings,
            commands::cleanup_backups,
            commands::auth_add_diagnose,
            commands::check_update,
            commands::apply_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Release builds are `windows_subsystem = "windows"`, so stdout is not
/// connected to anything and every `tracing` line is silently dropped. That
/// made launch/stop problems impossible to diagnose in the field. Write to a
/// file under %LOCALAPPDATA% as well.
fn init_logging() {
    use std::fs::OpenOptions;

    let dir = std::env::var("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("io.kilocode.steamshadow"))
        .or_else(|_| std::env::current_dir())
        .unwrap();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("launcher.log");

    // Keep the file from growing without bound across months of use.
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 4 * 1024 * 1024 {
            let _ = std::fs::rename(&path, dir.join("launcher.log.1"));
        }
    }

    match OpenOptions::new().create(true).append(true).open(&path) {
        Ok(file) => {
            tracing_subscriber::fmt()
                .with_writer(std::sync::Mutex::new(file))
                .with_ansi(false)
                .with_target(true)
                .with_thread_ids(true)
                .init();
            tracing::info!("=== launcher start (pid {}) ===", std::process::id());
        }
        Err(_) => {
            tracing_subscriber::fmt().init();
        }
    }
}

fn headless_launch(login: &str) -> Result<(), String> {
    let s = settings::load().map_err(|e| e.to_string())?;
    let ws = s
        .workspace
        .clone()
        .ok_or_else(|| "workspace not configured".to_string())?;
    let main =
        steam_paths::detect(s.main_steam_path_override.clone()).map_err(|e| e.to_string())?;
    let sb = sandboxie::detect();
    let accounts = workspace::list_accounts(&ws).map_err(|e| e.to_string())?;
    let account = accounts
        .into_iter()
        .find(|a| a.login == login)
        .ok_or_else(|| format!("account '{login}' not found"))?;
    let mode = launcher::LaunchMode::parse(&s.default_launch_mode).map_err(|e| e.to_string())?;

    let _ = launcher::launch(&ws, &main, &sb, &account, mode).map_err(|e| e.to_string())?;
    let _ = workspace::touch_last_launch(&ws, login);
    Ok(())
}
