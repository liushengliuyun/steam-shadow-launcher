use crate::error::{AppError, AppResult};
use crate::steam_paths::MainSteamInfo;
use serde::Serialize;
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use winreg::enums::*;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[allow(dead_code)]
const DETACHED_PROCESS: u32 = 0x0000_0008;
#[allow(dead_code)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

#[derive(Debug, Clone, Serialize)]
pub struct SandboxieInfo {
    pub installed: bool,
    #[serde(rename = "installDir")]
    pub install_dir: Option<PathBuf>,
    #[serde(rename = "startExe")]
    pub start_exe: Option<PathBuf>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunningSandbox {
    pub login: String,
    #[serde(rename = "boxName")]
    pub box_name: String,
    #[serde(rename = "startedAt")]
    pub started_at: u64,
    pub pids: Vec<u32>,
}

/// Map of `box_name -> unix_seconds_of_launch`. Keeps lightweight uptime data
/// across multiple command invocations in the same launcher session.
static LAUNCH_TIMES: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();

fn launch_times() -> &'static Mutex<HashMap<String, u64>> {
    LAUNCH_TIMES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn mark_launched(box_name: &str) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut m) = launch_times().lock() {
        m.insert(box_name.to_string(), now);
    }
}

fn read_install_dir() -> Option<PathBuf> {
    for sub in [
        r"SOFTWARE\Sandboxie-Plus",
        r"SOFTWARE\WOW6432Node\Sandboxie-Plus",
        r"SOFTWARE\Sandboxie",
        r"SOFTWARE\WOW6432Node\Sandboxie",
    ] {
        if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(sub, KEY_READ) {
            if let Ok(v) = k.get_value::<String, _>("Install_Dir") {
                let p = PathBuf::from(v);
                if p.exists() {
                    return Some(p);
                }
            }
            if let Ok(v) = k.get_value::<String, _>("InstallLocation") {
                let p = PathBuf::from(v);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    // Env-based fallbacks (works on D:\ / non-default ProgramFiles).
    let mut bases: Vec<PathBuf> = Vec::new();
    for env in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Ok(b) = std::env::var(env) {
            bases.push(PathBuf::from(b));
        }
    }
    bases.push(PathBuf::from(r"C:\Program Files"));
    bases.push(PathBuf::from(r"C:\Program Files (x86)"));
    for base in bases {
        for name in ["Sandboxie-Plus", "Sandboxie"] {
            let p = base.join(name);
            if p.join("Start.exe").exists() {
                return Some(p);
            }
        }
    }
    None
}

pub fn detect() -> SandboxieInfo {
    let dir = read_install_dir();
    let start = dir.as_ref().map(|d| d.join("Start.exe"));
    let installed = start.as_ref().map(|p| p.exists()).unwrap_or(false);
    SandboxieInfo {
        installed,
        install_dir: dir,
        start_exe: start,
        version: None,
    }
}

/// Properly query the process token for elevation status. The previous
/// heuristic (try to open HKLM\SOFTWARE with KEY_WRITE) returns true for
/// standard users on most Windows installs because HKLM\SOFTWARE grants
/// write access to "Authenticated Users" — that's why the launcher
/// happily reported "elevated" while Sandboxie still failed.
fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            size,
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}


/// Ensure the host's Steam Client Service (steamservice.exe) is up. When
/// Steam is launched for the first time after login, it starts this service
/// automatically; but if the user never started Steam, a sandboxed Steam
/// will hang forever on "Connecting" to the real service.
///
/// We side-step this by spawning the host `steam.exe -silent` just long
/// enough for steamservice.exe to appear, then shutting it down again. The
/// bootstrap client must NOT outlive the bootstrap: a stray host Steam owns
/// the real Steam* IPC objects and answers the in-box game's SteamAPI
/// identity/licence probes as the wrong account, which breaks in-box game
/// launches in confusing ways and quietly defeats any "is a host Steam
/// running?" troubleshooting step. (The shutdown was promised in this
/// comment since v0.1.0 but only implemented in v0.3.4.)
pub fn ensure_steam_client_service(main: &MainSteamInfo) -> AppResult<()> {
    if is_steamservice_running() {
        tracing::info!("ensure_steam_client_service: already running");
        return Ok(());
    }
    tracing::info!(
        "ensure_steam_client_service: spawning host steam.exe to bootstrap steamservice"
    );
    // -silent makes Steam start to tray only — enough to spin up the service
    // without stealing focus.
    let mut bootstrap = Command::new(&main.steam_exe)
        .arg("-silent")
        .current_dir(&main.install_dir)
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .map_err(|e| AppError::Process(format!("spawn host steam: {e}")))?;
    // Wait up to ~15s for steamservice.exe to appear (first boot is slow).
    let mut service_up = false;
    for i in 0..150 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if is_steamservice_running() {
            tracing::info!(
                "ensure_steam_client_service: steamservice up after {}ms",
                (i + 1) * 100
            );
            // Give the service a couple hundred ms to finish initialising
            // IPC endpoints before we hand off to the sandboxed client.
            std::thread::sleep(std::time::Duration::from_millis(500));
            service_up = true;
            break;
        }
    }
    // Shut the bootstrap client down on every exit path. The stray host
    // Steam owns the real Steam* IPC objects and answers the in-box game's
    // SteamAPI identity/licence probes as the wrong account, and it quietly
    // defeats any "is a host Steam running?" troubleshooting step.
    let _ = bootstrap.kill();
    let _ = bootstrap.wait();
    if !service_up {
        tracing::warn!(
            "ensure_steam_client_service: steamservice.exe did not appear within 15s; \
             continuing anyway, sandboxed Steam may hang on 'Connecting'."
        );
    }
    Ok(())
}

fn is_steamservice_running() -> bool {
    is_process_running("steamservice.exe")
}

fn is_process_running(name: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    unsafe {
        let snap = match CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            Ok(h) => h,
            Err(_) => return false,
        };
        if snap.is_invalid() {
            return false;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..std::mem::zeroed()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let pn = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if pn.eq_ignore_ascii_case(name) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

/// Use ShellExecuteExW with verb="runas" to trigger UAC, then WaitForSingleObject
/// for reliable completion. Returns process exit code.
fn shell_exec_runas_wait(installer: &std::path::Path, args: &str) -> std::io::Result<u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = installer
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let params: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();

    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
        hwnd: Default::default(),
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: PCWSTR::null(),
        nShow: SW_HIDE.0,
        hInstApp: Default::default(),
        lpIDList: std::ptr::null_mut(),
        lpClass: PCWSTR::null(),
        hkeyClass: Default::default(),
        dwHotKey: 0,
        Anonymous: Default::default(),
        hProcess: HANDLE::default(),
    };

    unsafe {
        ShellExecuteExW(&mut sei as *mut _)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        if sei.hProcess.is_invalid() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "ShellExecuteExW: no process handle (user canceled UAC?)",
            ));
        }
        let wait = WaitForSingleObject(sei.hProcess, INFINITE);
        if wait != WAIT_OBJECT_0 {
            let _ = CloseHandle(sei.hProcess);
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("WaitForSingleObject: 0x{:x}", wait.0),
            ));
        }
        let mut code: u32 = 1;
        let _ = GetExitCodeProcess(sei.hProcess, &mut code);
        let _ = CloseHandle(sei.hProcess);
        Ok(code)
    }
}

/// Install Sandboxie silently. The installer is expected to be a sidecar/resource.
pub fn install_silent(installer_path: &std::path::Path) -> AppResult<()> {
    if !installer_path.exists() {
        return Err(AppError::NotFound(format!(
            "installer not found: {}",
            installer_path.display()
        )));
    }
    // Sandboxie-Plus v1.17+ uses **Inno Setup** (not NSIS), so /VERYSILENT is the
    // correct flag and /S is ignored — which is why /S used to pop up the wizard.
    // We try Inno first, then NSIS, then Qt-IFW as a fallback for any future repackaging.
    let attempts: &[&str] = &[
        "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-",
        "/S",
        "--silent",
    ];
    let elevated = is_elevated();
    tracing::info!(
        "install_silent: elevated={} installer={}",
        elevated,
        installer_path.display()
    );
    let mut last_err: Option<String> = None;
    for args in attempts {
        tracing::info!("install_silent: trying args: {}", args);
        let result = if elevated {
            Command::new(installer_path)
                .args(args.split_whitespace())
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.code().unwrap_or(-1) as u32)
        } else {
            shell_exec_runas_wait(installer_path, args)
        };
        match result {
            Ok(code) if code == 0 => {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let info = detect();
                tracing::info!(
                    "install_silent: exit=0 after args {:?}, detected installed={}",
                    args,
                    info.installed
                );
                if info.installed {
                    return Ok(());
                }
                last_err = Some(format!("args '{}' exit=0 but Sandboxie not detected", args));
            }
            Ok(code) => {
                tracing::warn!("install_silent: args {:?} exit={}", args, code);
                last_err = Some(format!("args '{}' exit={}", args, code));
            }
            Err(e) => {
                tracing::warn!("install_silent: args {:?} err={}", args, e);
                last_err = Some(format!("args '{}' err: {}", args, e));
                // UAC cancelled - abort cascade, no point prompting again.
                if e.to_string().contains("canceled UAC") {
                    break;
                }
            }
        }
    }
    Err(AppError::Process(format!(
        "silent install failed: {}",
        last_err.unwrap_or_else(|| "unknown".into())
    )))
}

fn box_name(login: &str) -> String {
    use sha1::{Digest, Sha1};
    let hash = format!("{:x}", Sha1::digest(login.to_ascii_lowercase().as_bytes()));
    format!("SteamShadow_{}", &hash[..20])
}

/// Query sandbox membership for a PID. API failures fail closed before a kill.
pub fn process_box(pid: u32) -> AppResult<Option<String>> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::{
        Foundation::FreeLibrary,
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW},
    };
    unsafe {
        let loaded = GetModuleHandleW(windows::core::w!("SbieDll.dll")).ok();
        let info = detect();
        let module = if let Some(module) = loaded {
            module
        } else {
            let Some(dir) = info.install_dir else {
                return Ok(None);
            };
            let path: Vec<u16> = dir
                .join("SbieDll.dll")
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect();
            LoadLibraryW(windows::core::PCWSTR(path.as_ptr()))
                .map_err(|_| AppError::Process("SANDBOX_PROCESS_CHECK_FAILED".into()))?
        };
        type Query = unsafe extern "system" fn(
            *mut std::ffi::c_void,
            *mut u16,
            *mut u16,
            *mut u16,
            *mut u32,
        ) -> i32;
        let proc = GetProcAddress(module, windows::core::s!("SbieApi_QueryProcess"));
        let result = if let Some(proc) = proc {
            let query: Query = std::mem::transmute(proc);
            let mut name = [0u16; 34];
            let status = query(
                pid as usize as *mut _,
                name.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if status == 0 {
                let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                Ok(if len == 0 {
                    None
                } else {
                    Some(String::from_utf16_lossy(&name[..len]))
                })
            } else if matches!(status as u32, 0xc000000b | 0xc0000008 | 0xc0000034) {
                // Invalid CID/handle/not-found: PID is not registered as boxed.
                Ok(None)
            } else {
                Err(AppError::Process("SANDBOX_PROCESS_CHECK_FAILED".into()))
            }
        } else {
            Err(AppError::Process("SANDBOX_PROCESS_CHECK_FAILED".into()))
        };
        if loaded.is_none() {
            let _ = FreeLibrary(module);
        }
        result
    }
}

pub fn prepare_current_box(login: &str, steam_dir: PathBuf) -> AppResult<()> {
    crate::workspace::validate_login(login)?;
    if process_box(std::process::id())?.is_none() {
        return Err(AppError::Process("SANDBOX_HELPER_REQUIRES_BOX".into()));
    }
    let main = crate::steam_paths::detect(Some(steam_dir))?;
    match crate::switcher::patch_loginusers(&main, login) {
        Ok(()) => {}
        Err(AppError::NotFound(_)) => { /* New profile: Steam presents its login screen. */ }
        Err(e) => return Err(e),
    }
    crate::switcher::write_autologin(login)
}

fn resolved_box_name(info: &SandboxieInfo, login: &str) -> String {
    // Reuse the original box (and its virtual profile) only when its explicit
    // account title agrees. Collision owners never get silently reassigned.
    if let Some(path) = ini_path(info) {
        if let Ok(ini) = crate::sandbox_config::Ini::read(&path) {
            for (name, owner) in crate::sandbox_config::managed_boxes(&ini.text) {
                if owner.eq_ignore_ascii_case(login) {
                    return name;
                }
            }
        }
    }
    box_name(login)
}

/// Returns true if SandMan.exe (the Sandboxie tray UI / portable-mode driver
/// loader) is currently running.
fn is_sandman_running() -> bool {
    is_process_running("SandMan.exe")
}

/// Run a one-shot elevated copy of this exe with `--create-box=<login>` and
/// wait for it. The elevated child only writes Sandboxie.ini — it never spawns
/// Start.exe, which is what hangs under elevation.
fn create_box_elevated(login: &str) -> AppResult<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe()?;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let params: Vec<u16> = format!("--create-box={login}\0").encode_utf16().collect();

    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };

    unsafe {
        ShellExecuteExW(&mut sei as *mut _)
            .map_err(|e| AppError::Process(format!("create box (UAC): {e}")))?;
        if sei.hProcess.is_invalid() {
            return Err(AppError::Process("create box (UAC): no process".into()));
        }
        let waited = WaitForSingleObject(sei.hProcess, 120_000);
        let mut code: u32 = 1;
        let _ = GetExitCodeProcess(sei.hProcess, &mut code);
        let _ = CloseHandle(sei.hProcess);
        if waited != WAIT_OBJECT_0 {
            return Err(AppError::Process(
                "create box: administrator prompt timed out or was dismissed".into(),
            ));
        }
        if code != 0 {
            return Err(AppError::Process(format!(
                "create box: elevated helper exited with {code}"
            )));
        }
    }
    tracing::info!("create_box_elevated: box for {login} created");
    Ok(())
}

/// Make sure SandMan.exe is running so the Sandboxie driver is loaded.
/// Spawn it detached + autorun behaviour (no UI popup) if not.
fn ensure_sandman_running(info: &SandboxieInfo) -> AppResult<()> {
    if is_sandman_running() {
        return Ok(());
    }
    let dir = info
        .install_dir
        .as_ref()
        .ok_or_else(|| AppError::NotFound("Sandboxie install dir unknown".into()))?;
    let sandman = dir.join("SandMan.exe");
    if !sandman.exists() {
        return Err(AppError::NotFound(format!(
            "SandMan.exe not found at {}",
            sandman.display()
        )));
    }
    tracing::info!("ensure_sandman_running: spawning {}", sandman.display());
    // `--autorun` makes SandMan start straight to tray without showing the
    // main window. Detach via DETACHED_PROCESS so it survives our exit.
    Command::new(&sandman)
        .arg("--autorun")
        .current_dir(dir)
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .map_err(|e| AppError::Process(format!("spawn SandMan.exe: {e}")))?;
    // Wait up to ~3s for the driver to come up.
    for i in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if is_sandman_running() {
            // Brief extra wait so the driver is fully initialised before
            // Start.exe tries to use it.
            std::thread::sleep(std::time::Duration::from_millis(400));
            tracing::info!(
                "ensure_sandman_running: SandMan up after {}ms",
                (i + 1) * 100
            );
            return Ok(());
        }
    }
    Err(AppError::Process(
        "SandMan.exe failed to start within 3s".into(),
    ))
}

fn windir() -> PathBuf {
    if let Ok(v) = std::env::var("WINDIR") {
        return PathBuf::from(v);
    }
    if let Ok(v) = std::env::var("SystemRoot") {
        return PathBuf::from(v);
    }
    PathBuf::from(r"C:\Windows")
}

fn ini_path(info: &SandboxieInfo) -> Option<PathBuf> {
    // Match the driver's Conf_Read order: custom IniPath, installation, Windows.
    // Sandboxie-Plus.ini stores SandMan UI preferences, NOT sandbox definitions.
    let custom = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services\SbieDrv", KEY_READ)
        .ok()
        .and_then(|key| key.get_value::<String, _>("IniPath").ok())
        .map(|path| PathBuf::from(path.strip_prefix(r"\??\").unwrap_or(&path)));
    select_ini_path(custom, info.install_dir.as_deref(), &windir())
}

fn select_ini_path(
    custom: Option<PathBuf>,
    install: Option<&std::path::Path>,
    windows: &std::path::Path,
) -> Option<PathBuf> {
    custom
        .filter(|p| p.is_file())
        .or_else(|| {
            install
                .map(|p| p.join("Sandboxie.ini"))
                .filter(|p| p.is_file())
        })
        .or_else(|| install.map(|_| windows.join("Sandboxie.ini")))
}

#[cfg(test)]
mod config_path_tests {
    use super::*;

    #[test]
    fn box_names_fit_sdk_and_distinguish_punctuation() {
        let names: std::collections::HashSet<_> = ["foo-bar", "foo.bar", "foo_bar"]
            .map(box_name)
            .into_iter()
            .collect();
        assert_eq!(names.len(), 3);
        assert!(names.iter().all(|name| name.len() < 34));
        assert_eq!(box_name("DEMO"), box_name("demo"));
    }

    #[test]
    fn follows_driver_precedence_and_ignores_sandman_preferences() {
        let root =
            std::env::temp_dir().join(format!("steam-shadow-path-test-{}", rand::random::<u64>()));
        let home = root.join("home");
        let windows = root.join("windows");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir(&windows).unwrap();
        let custom = root.join("custom.ini");
        let system_ini = windows.join("Sandboxie.ini");
        let home_ini = home.join("Sandboxie.ini");
        let ui_ini = windows.join("Sandboxie-Plus.ini");
        std::fs::write(&ui_ini, "[Options]").unwrap();
        std::fs::write(&system_ini, "[DefaultBox]").unwrap();
        assert_eq!(
            select_ini_path(None, Some(&home), &windows),
            Some(system_ini.clone())
        );
        std::fs::write(&home_ini, "[DefaultBox]").unwrap();
        assert_eq!(
            select_ini_path(None, Some(&home), &windows),
            Some(home_ini.clone())
        );
        std::fs::write(&custom, "[DefaultBox]").unwrap();
        assert_eq!(
            select_ini_path(Some(custom.clone()), Some(&home), &windows),
            Some(custom.clone())
        );
        assert_eq!(
            select_ini_path(Some(root.join("missing.ini")), Some(&home), &windows),
            Some(home_ini.clone())
        );
        for path in [custom, system_ini, home_ini, ui_ini] {
            std::fs::remove_file(path).unwrap();
        }
        for path in [home, windows, root] {
            std::fs::remove_dir(path).unwrap();
        }
    }
}

pub fn ensure_box(info: &SandboxieInfo, main: &MainSteamInfo, login: &str) -> AppResult<String> {
    static CONFIG_LOCK: Mutex<()> = Mutex::new(());
    let _guard = CONFIG_LOCK.lock().unwrap();
    let name = resolved_box_name(info, login);
    let ini = ini_path(info).ok_or_else(|| AppError::NotFound("Sandboxie not installed".into()))?;
    tracing::info!("ensure_box: name={} ini={}", name, ini.display());
    let mut config = crate::sandbox_config::Ini::read(&ini)?;
    let templates = info
        .install_dir
        .as_ref()
        .map(|d| crate::sandbox_config::Ini::read(&d.join("Templates.ini")))
        .transpose()?
        .map(|i| i.text)
        .unwrap_or_default();
    config.text = crate::sandbox_config::repair_templates(&config.text, &templates);
    // Optional compatibility templates vary by Sandboxie version. There is no
    // built-in Steam template: use the explicit Steam rules below instead.
    let mut template_defaults = String::new();
    for template in ["OpenBluetooth", "SkipHook"] {
        if crate::sandbox_config::has_template(&templates, template)
            || crate::sandbox_config::has_template(&config.text, template)
        {
            template_defaults.push_str(&format!("Template={template}\n"));
        }
    }
    let main_dir = main.install_dir.display().to_string();
    config.text = crate::sandbox_config::isolate_steam(&config.text, &main_dir);

    // Every Steam library folder must be writable from inside the box,
    // otherwise games that live outside the client directory are downloaded
    // *into* the sandbox (~65 GB was observed in one box) and the box becomes
    // unusably slow to open. The client dir already has rules; add the rest.
    let main_steamapps = main.install_dir.join("steamapps");
    let mut library_rules = String::new();
    for steamapps in crate::library::library_steamapps(main) {
        if steamapps == main_steamapps {
            continue;
        }
        let lib_s = steamapps.display().to_string();
        library_rules.push_str(&format!("OpenFilePath={lib_s}\\*\n"));
        library_rules.push_str(&format!("OpenFilePath={lib_s}\n"));
    }
    if !library_rules.is_empty() {
        tracing::info!("ensure_box: extra library rules:\n{}", library_rules);
    }

    let block = format!(
        "Enabled=y\n\
        BoxNameTitle=SS:{login}\n\
        BorderColor=#66ffcc,off,0\n\
        ConfigLevel=10\n\
        AutoRecover=n\n\
        BlockNetworkFiles=n\n\
        {template_defaults}\
        OpenFilePath={main_dir}\\steamapps\\*\n\
        OpenFilePath={main_dir}\\steamapps\n\
        {library_rules}\
        OpenWinClass=SDL_app\n\
        CopyLimitKb=1048576\n\
        CopyLimitSilent=y\n\
        NotifyStartRunAccessDenied=n\n\
        NotifyDirectAccessAvailable=n\n\
        NotifyInternetAccessDenied=n\n\
        NotifyNoInternetAccess=n\n\
        AlertProcess=n\n\
        AlertFolder=n\n\
        AlertFile=n\n\
        AlertBeforeStart=n\n\
        ConfirmLowLabel=n\n\
        MsiInstallerExemptions=y\n\
        StartRunAlertDenied=n\n\
        AutoDelete=n\n\
        NeverDelete=y\n\
        ShowSandboxTip=n\n\
        ApplyElevateCreateProcessFix=y\n\
        DropAdminRights=n\n\
        UseRpcMonAsService=y\n\
        BlockSoftwareUpdaters=n\n\
        SeparateUserFolders=y\n\
        HideMessage=*\n\
        NoSbieDesk=y\n\
        NoSecurityCheck=n\n\
        NoUACProxy=y\n\
        SuppressMessage=*\n"
    );
    // Capture whether the box already exists in the *on-disk* config BEFORE
    // merging, otherwise the guard below is vacuous: merge_section inserts the
    // section into `config.text`, so managed_boxes() would always find it and
    // an unelevated launcher would happily pass a non-existent box name to
    // Start.exe — which Sandboxie rejects with "invalid sandbox name".
    let box_already_existed = crate::sandbox_config::has_box(&config.text, &name);
    config.text = crate::sandbox_config::merge_section(&config.text, &name, &block);
    // Writing Sandboxie.ini requires administrator rights, but running
    // Start.exe does not — and elevated Start.exe is what makes the box open
    // unreliably on this machine. So an unelevated launcher treats the config
    // as read-only: if the box already exists, carry on; if not, say so and
    // let launch_in_box create it through a one-shot UAC helper.
    if is_elevated() {
        config.save(&ini)?;
    } else if !box_already_existed {
        return Err(AppError::NotReady(format!(
            "Sandbox '{name}' is not configured yet. Start the launcher once as administrator so it can create the box; after that it works unelevated."
        )));
    }
    Ok(name)
}

fn reload_config(info: &SandboxieInfo) -> AppResult<()> {
    let Some(start) = &info.start_exe else {
        return Ok(());
    };
    // `/reload` normally exits at once, but the same handle-inheritance
    // problem that affects the other Start.exe calls can make `.status()`
    // wait for ever. Run it on a worker thread with a deadline and carry on
    // regardless — a stale config is recovered by the ensure_box call that
    // happens before this.
    let start = start.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let ok = Command::new(&start)
            .arg("/reload")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        let _ = tx.send(ok);
    });
    match rx.recv_timeout(std::time::Duration::from_secs(10)) {
        Ok(true) => Ok(()),
        Ok(false) => {
            tracing::warn!("reload_config: Start.exe /reload reported failure");
            Ok(())
        }
        Err(_) => {
            tracing::warn!("reload_config: /reload did not finish in 10s; continuing");
            Ok(())
        }
    }
}

/// Run the in-box prepare helper (writes loginusers.vdf + AutoLoginUser).
///
/// `Start.exe /wait` is unusable on some Windows installs: it waits on a
/// handle that is never signalled, so `.status()` blocks for ever and the
/// launch never reaches the actual `steam.exe` step. We therefore do NOT pass
/// `/wait`; instead we spawn the helper and poll for the file it rewrites.
/// A prepare that never lands is tolerated — the box still starts Steam, it
/// just opens the account picker instead of auto-logging in.
fn prepare_box_with_timeout(
    start: &std::path::Path,
    box_name: &str,
    login: &str,
    steam_dir: &std::path::Path,
) -> AppResult<()> {
    const PREPARE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);
    const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(250);

    // The helper runs *inside* the box, so its writes land in the box's
    // virtual view of the file, not the host one. Watch whichever of the two
    // paths actually changes.
    let host_vdf = steam_dir.join("config").join("loginusers.vdf");
    let box_vdf = sandbox_virtual_path(box_name, &host_vdf);
    let mut watched: Vec<PathBuf> = vec![host_vdf];
    if let Some(p) = box_vdf {
        watched.push(p);
    }
    let before: Vec<_> = watched.iter().map(|p| mtime_of(p)).collect();

    let child = Command::new(start)
        .arg(format!("/box:{box_name}"))
        .arg(std::env::current_exe()?)
        .arg(format!("--prepare-sandbox={login}"))
        .arg(format!("--steam-dir={}", steam_dir.display()))
        .spawn()
        .map_err(|e| AppError::Process(format!("prepare spawn failed: {e}")))?;

    // The helper runs inside the box; Start.exe returns immediately after
    // handing the command line over, so the handle here is not the helper.
    drop(child);

    let deadline = std::time::Instant::now() + PREPARE_TIMEOUT;
    while std::time::Instant::now() < deadline {
        for (i, path) in watched.iter().enumerate() {
            let now = mtime_of(path);
            if now.is_some() && now != before[i] {
                tracing::info!("prepare_box_with_timeout: {} refreshed", path.display());
                return Ok(());
            }
        }
        std::thread::sleep(POLL_INTERVAL);
    }

    tracing::warn!(
        "prepare_box_with_timeout: timed out after {:?}; continuing anyway",
        PREPARE_TIMEOUT
    );
    Ok(())
}

/// Map a host path (e.g. `C:\Program Files\Steam\config\loginusers.vdf`) to the
/// sandbox's virtual copy:
/// `%ProgramData%\Sandbox\<user>\<box>\drive\C\Program Files\Steam\config\loginusers.vdf`
///
/// Sandboxie lower-cases directory components in its store, so try both the
/// original and the fully lower-cased spelling. Returns `None` when no
/// virtual copy exists yet (the box has never run that program).
fn sandbox_virtual_path(box_name: &str, host_path: &std::path::Path) -> Option<PathBuf> {
    let user = std::env::var("USERNAME").ok()?;
    let root = PathBuf::from(r"C:\Sandbox").join(&user).join(box_name).join("drive");

    let mut rel = PathBuf::new();
    for comp in host_path.components() {
        match comp {
            std::path::Component::Prefix(p) => {
                // "C:" -> "C"
                let s = p.as_os_str().to_string_lossy().trim_end_matches(':').to_string();
                rel.push(s);
            }
            std::path::Component::RootDir => {}
            std::path::Component::Normal(n) => rel.push(n),
            _ => {}
        }
    }

    let candidate = root.join(&rel);
    if candidate.exists() {
        return Some(candidate);
    }
    let lowered: PathBuf = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect();
    let candidate = root.join(lowered);
    if candidate.exists() {
        return Some(candidate);
    }
    None
}

fn mtime_of(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Bring the freshly launched boxed Steam's window onto the primary screen.
///
/// Sandboxed Steam frequently creates its window at `(-21333,-21333)` (the
/// tray position) or off-screen. The window lives in `steamwebhelper.exe`, so
/// we look for windows owned by the *new* helper processes rather than by
/// `steam.exe` (whose `MainWindowHandle` is always zero and made earlier
/// versions report a false "no window" failure).
///
/// Best effort: never fails the launch, because a missing window only means
/// the user has to click the tray icon.
pub fn bring_boxed_window_on_screen(since: std::time::SystemTime) {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow,
        SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
    };

    const MAX_WAIT: std::time::Duration = std::time::Duration::from_secs(240);
    const POLL: std::time::Duration = std::time::Duration::from_secs(2);

    struct Ctx {
        pids: Vec<u32>,
        found: Vec<HWND>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !ctx.pids.contains(&pid) {
            return BOOL(1);
        }
        // Only "Steam" titled windows; ignore IME/dummy/tray windows.
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 || len > 256 {
            return BOOL(1);
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let n = GetWindowTextW(hwnd, &mut buf);
        let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        if title == "Steam" {
            ctx.found.push(hwnd);
        }
        BOOL(1)
    }

    let start = std::time::Instant::now();
    while start.elapsed() < MAX_WAIT {
        let candidates = crate::steam_process::find_steam_ui_processes(since);
        // Prefer sandboxed helpers: the host Steam also spawns webhelpers, and
        // grabbing the host window would move the wrong client around.
        let pids: Vec<u32> = candidates
            .iter()
            .filter(|p| p.sandboxed)
            .map(|p| p.pid)
            .collect();
        let pids = if pids.is_empty() {
            // process_box() can fail without elevation; fall back to all fresh.
            candidates
                .iter()
                .filter(|p| p.is_newer_than(since))
                .map(|p| p.pid)
                .collect()
        } else {
            pids
        };
        if pids.is_empty() {
            std::thread::sleep(POLL);
            continue;
        }

        let mut ctx = Ctx {
            pids,
            found: Vec::new(),
        };
        unsafe {
            let _ = EnumWindows(
                Some(enum_cb),
                LPARAM(&mut ctx as *mut Ctx as isize),
            );
        }

        // Pick the largest window: the tray stand-in is only ~158x26.
        let mut best: Option<(HWND, i32)> = None;
        for hwnd in &ctx.found {
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(*hwnd, &mut rect) }.is_err() {
                continue;
            }
            let area = (rect.right - rect.left) * (rect.bottom - rect.top);
            if best.map_or(true, |(_, a)| area > a) {
                best = Some((*hwnd, area));
            }
        }

        if let Some((hwnd, area)) = best {
            if area > 100_000 {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = SetWindowPos(
                        hwnd,
                        HWND::default(),
                        120,
                        120,
                        1400,
                        900,
                        SWP_SHOWWINDOW,
                    );
                    let _ = SetForegroundWindow(hwnd);
                }
                // If Steam re-minimises straight away, retry once more.
                std::thread::sleep(std::time::Duration::from_millis(800));
                let iconic = unsafe { IsIconic(hwnd).as_bool() };
                if iconic {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    continue;
                }
                tracing::info!(
                    "bring_boxed_window_on_screen: placed steam window area={}",
                    area
                );
                return;
            }
        }

        std::thread::sleep(POLL);
    }
    tracing::warn!("bring_boxed_window_on_screen: no Steam window appeared within timeout");
}

pub fn launch_in_box(info: &SandboxieInfo, main: &MainSteamInfo, login: &str) -> AppResult<u32> {
    // Repair legacy templates before SandMan reads the config and raises SBIE1411.
    //
    // Writing Sandboxie.ini needs admin, but only once per box. Rather than
    // failing with "run me as administrator" (which also makes Start.exe hang),
    // run a one-shot elevated copy of ourselves that does nothing but write the
    // config. The launcher itself stays unelevated.
    let name = match ensure_box(info, main, login) {
        Ok(n) => n,
        Err(AppError::NotReady(_)) if !is_elevated() => {
            tracing::info!("launch_in_box: box missing and launcher unelevated; creating it via UAC");
            create_box_elevated(login)?;
            ensure_box(info, main, login)?
        }
        Err(e) => return Err(e),
    };
    // Portable mode: Sandboxie driver is only loaded while SandMan.exe runs.
    // Without it, Start.exe silently exits with code 1 and the box never opens.
    ensure_sandman_running(info)?;
    reload_config(info)?;
    let start = info
        .start_exe
        .clone()
        .ok_or_else(|| AppError::NotFound("Start.exe not found".into()))?;
    tracing::info!(
        "launch_in_box: start='{}' box={} steam='{}' login={}",
        start.display(),
        name,
        main.steam_exe.display(),
        login
    );
    prepare_box_with_timeout(&start, &name, login, &main.install_dir)?;
    // Snapshot the clock so bring_boxed_window_on_screen only considers
    // processes this launch created.
    let launch_started = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(5))
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    // Do NOT use `.output()` here. It redirects stdout/stderr and blocks until
    // the pipes close — but sandboxed Steam leaves long-lived children
    // (steamwebhelper.exe) that inherit those handles, so the pipes stay open
    // for as long as Steam runs and `.output()` never returns. That is what
    // made the UI hang and made `Stop` appear to do nothing.
    // Steam must be started with a non-elevated token; see spawn_start_exe.
    spawn_start_exe(
        &start,
        &[
            format!("/box:{name}"),
            main.steam_exe.display().to_string(),
        ],
    )?;

    tracing::info!("launch_in_box: waiting for sandboxed steam.exe in box {name}");

    // Confirm Steam actually appeared instead of trusting Start.exe's exit code
    // (which it may never produce).
    //
    // Opening a box that was just terminated often fails silently the first
    // time: Start.exe exits and nothing starts, then the very next attempt on
    // the settled box works. Retry once after letting Sandboxie settle.
    // First attempt: short wait. A failed open shows up almost immediately.
    if !wait_for_steam_in_box_timeout(&name, launch_started, std::time::Duration::from_secs(12)) {
        tracing::warn!("launch_in_box: first attempt did not start Steam; retrying once");
        std::thread::sleep(std::time::Duration::from_secs(4));
        let retry_at = std::time::SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(5))
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        spawn_start_exe(
            &start,
            &[
                format!("/box:{name}"),
                main.steam_exe.display().to_string(),
            ],
        )?;
        let target2 = name.clone();
        std::thread::spawn(move || {
            tracing::info!("waiting for Steam window in box {}", target2);
            bring_boxed_window_on_screen(retry_at);
        });
        if !wait_for_steam_in_box(&name, retry_at) {
            return Err(AppError::Process(format!(
                "Sandboxie opened box '{name}' but no sandboxed steam.exe appeared after two attempts. \
                 Check Sandman is running and the box is enabled."
            )));
        }
    }

    mark_launched(&name);
    // Steam is up. Move its UI window on-screen in the background so the hot
    // path returns immediately.
    let target = name.clone();
    std::thread::spawn(move || {
        tracing::info!("waiting for Steam window in box {}", target);
        bring_boxed_window_on_screen(launch_started);
    });
    Ok(0)
}

/// Wait until at least one `steam.exe` reports `box_name` as its sandbox.
/// `process_box` may fail without elevation; in that case fall back to
/// "a steam.exe started within the last two minutes".
/// Start `Start.exe` with a *filtered* (non-elevated) token when we are running
/// elevated.
///
/// Sandboxie's `Start.exe` fails to bring up a program in the box when the
/// caller is running with a high-integrity token: the spawned image never
/// initialises inside the sandbox and `Start.exe` waits for ever. Calling it
/// unelevated works, which is the normal way users launch sandboxed apps.
/// The launcher itself needs admin for other steps (creating boxes, reading
/// the ini), so we drop the token for this single call instead.
fn spawn_start_exe(start: &std::path::Path, args: &[String]) -> AppResult<()> {
    use std::os::windows::process::CommandExt;

    // Sandboxed Steam is started exactly the way a terminal would do it: a
    // plain spawn, no console flags, no redirection. Every variation tried
    // earlier (CREATE_NO_WINDOW, DETACHED_PROCESS, no flags, cmd.exe /c start)
    // made Start.exe return without bringing up the sandboxed program on this
    // machine, while a plain spawn from any parent works.
    tracing::info!(
        "spawn_start_exe: exe='{}' args={:?} elevated={}",
        start.display(),
        args,
        is_elevated()
    );
    let child = Command::new(start)
        .args(args)
        .creation_flags(0)
        .spawn()
        .map_err(|e| AppError::Process(format!("Sandboxie Start.exe spawn: {e}")))?;
    tracing::info!("spawn_start_exe: spawned pid={}", child.id());
    Ok(())
}


fn wait_for_steam_in_box(box_name: &str, since: std::time::SystemTime) -> bool {
    wait_for_steam_in_box_timeout(box_name, since, std::time::Duration::from_secs(45))
}

/// Same as `wait_for_steam_in_box` with an explicit deadline. The first
/// attempt uses a short one: a Start.exe that never opens the box shows up as
/// "no new steam.exe" almost immediately, and waiting the full timeout before
/// retrying just leaves the user staring at a spinner.
fn wait_for_steam_in_box_timeout(
    box_name: &str,
    since: std::time::SystemTime,
    max_wait: std::time::Duration,
) -> bool {
    let max_wait = max_wait;
    const POLL: std::time::Duration = std::time::Duration::from_millis(500);
    let started = std::time::Instant::now();

    // If we cannot query box membership at all, fall back to "a steam.exe
    // started after `since` is running". Decide this ONCE up front rather than
    // per iteration: a host Steam that happens to be running must never satisfy
    // the check.
    let can_query = {
        let procs = crate::steam_process::find_steam_processes();
        procs.is_empty()
            || procs
                .iter()
                .any(|p| crate::sandboxie::process_box(p.pid).is_ok())
    };
    if !can_query {
        tracing::warn!(
            "wait_for_steam_in_box: cannot query sandbox membership; \
             using process-age heuristic"
        );
    }

    while started.elapsed() < max_wait {
        let procs = crate::steam_process::find_steam_processes();
        for p in &procs {
            // Ignore instances that predate this launch.
            if !crate::steam_process::process_is_newer_than(p.pid, since) {
                continue;
            }
            if can_query {
                if let Ok(Some(b)) = crate::sandboxie::process_box(p.pid) {
                    if b.eq_ignore_ascii_case(box_name) {
                        tracing::info!(
                            "wait_for_steam_in_box: new pid {} is in box {}",
                            p.pid,
                            box_name
                        );
                        return true;
                    }
                }
                continue;
            }
            // Age-based fallback: a `steam.exe` created after we started the
            // launch is ours.
            tracing::info!(
                "wait_for_steam_in_box: new steam.exe pid {} (box unknown)",
                p.pid
            );
            return true;
        }
        std::thread::sleep(POLL);
    }
    tracing::warn!(
        "wait_for_steam_in_box: no NEW steam.exe in '{}' after {:?}",
        box_name,
        max_wait
    );
    false
}

/// List SteamShadow_* boxes that currently have at least one running process.
/// We use `Start.exe /box:NAME /list_pids` and check each SteamShadow_*
/// section in the ini.
pub fn list_running(info: &SandboxieInfo) -> Vec<RunningSandbox> {
    let mut out = Vec::new();
    let Some(start) = info.start_exe.as_ref() else {
        return out;
    };
    let Some(ini) = ini_path(info) else {
        return out;
    };
    let txt = match crate::sandbox_config::Ini::read(&ini) {
        Ok(t) => t.text,
        Err(_) => return out,
    };
    for (name, login) in crate::sandbox_config::managed_boxes(&txt) {
        let pids = list_box_pids(start, &name);
        if pids.is_empty() {
            continue;
        }
        let started = launch_times()
            .lock()
            .ok()
            .and_then(|m| m.get(&name).copied())
            .unwrap_or(0);
        out.push(RunningSandbox {
            login,
            box_name: name.to_string(),
            started_at: started,
            pids,
        });
    }
    out
}

fn list_box_pids(_start: &std::path::Path, box_name: &str) -> Vec<u32> {
    // Sandboxie's `Start.exe` does NOT accept a `/list_pids` switch (the
    // earlier code raised "Invalid command line parameter"). The supported
    // way to enumerate sandboxed PIDs is `SbieApi_EnumProcessEx` exported
    // from `SbieDll.dll`.
    enum_box_pids_via_sbiedll(box_name).unwrap_or_default()
}

fn enum_box_pids_via_sbiedll(box_name: &str) -> Option<Vec<u32>> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    // Build candidate list dynamically: install-dir (from registry) first,
    // then env-based ProgramFiles, then hardcoded C:\ as last resort.
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = read_install_dir() {
        candidates.push(dir.join("SbieDll.dll"));
    }
    for env in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Ok(b) = std::env::var(env) {
            for name in ["Sandboxie-Plus", "Sandboxie"] {
                candidates.push(PathBuf::from(&b).join(name).join("SbieDll.dll"));
            }
        }
    }
    for base in [r"C:\Program Files", r"C:\Program Files (x86)"] {
        for name in ["Sandboxie-Plus", "Sandboxie"] {
            candidates.push(PathBuf::from(base).join(name).join("SbieDll.dll"));
        }
    }

    unsafe {
        let mut hmod: HMODULE = HMODULE::default();
        for c in &candidates {
            if !c.exists() {
                continue;
            }
            let w: Vec<u16> = c
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            if let Ok(h) = LoadLibraryW(PCWSTR(w.as_ptr())) {
                if !h.is_invalid() {
                    hmod = h;
                    break;
                }
            }
        }
        if hmod.is_invalid() {
            // Last resort: rely on PATH (Sandboxie install adds itself).
            let w: Vec<u16> = OsStr::new("SbieDll.dll")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            if let Ok(h) = LoadLibraryW(PCWSTR(w.as_ptr())) {
                hmod = h;
            }
        }
        if hmod.is_invalid() {
            return None;
        }

        // LONG SbieApi_EnumProcessEx(
        //     const WCHAR* box_name,   // empty/NULL = all boxes
        //     BOOLEAN all_sessions,
        //     ULONG  which_session,    // -1 = all
        //     ULONG* pids,             // pids[0] in: max, out: count; pids[1..] PIDs
        //     ULONG* boxed_count_opt);
        type EnumProcEx = unsafe extern "system" fn(*const u16, u8, u32, *mut u32, *mut u32) -> i32;

        let proc = GetProcAddress(hmod, windows::core::s!("SbieApi_EnumProcessEx"));
        let func: EnumProcEx = match proc {
            Some(p) => std::mem::transmute(p),
            None => {
                let _ = FreeLibrary(hmod);
                return None;
            }
        };

        let box_w: Vec<u16> = OsStr::new(box_name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut buf: [u32; 512] = [0; 512];
        buf[0] = 511; // capacity hint — convention used by Sandboxie SDK examples.
        let rc = func(
            box_w.as_ptr(),
            0,
            u32::MAX,
            buf.as_mut_ptr(),
            std::ptr::null_mut(),
        );
        let _ = FreeLibrary(hmod);
        if rc != 0 {
            return None;
        }
        let count = buf[0] as usize;
        if count == 0 || count >= buf.len() {
            // Either truly empty or buffer convention mismatch — return empty.
            if count == 0 {
                return Some(Vec::new());
            }
            return None;
        }
        Some(buf[1..=count].to_vec())
    }
}

/// Gracefully shut down a sandboxed Steam (`steam.exe -shutdown` inside the
/// box), wait up to 3s, then terminate only that box.
///
/// Neither step may use `.status()`/`.output()`: sandboxed children inherit
/// the pipes, so those calls wait for Steam to exit — which is exactly what
/// they are trying to cause. We spawn and poll instead.
pub fn stop_box(info: &SandboxieInfo, login: &str) -> AppResult<()> {
    let name = resolved_box_name(info, login);
    let start = info
        .start_exe
        .clone()
        .ok_or_else(|| AppError::NotFound("Start.exe not found".into()))?;
    let main = crate::steam_paths::detect(crate::settings::load()?.main_steam_path_override)?;
    tracing::info!("stop_box: graceful -shutdown into box={}", name);
    let _ = Command::new(&start)
        .arg(format!("/box:{name}"))
        .arg(&main.steam_exe)
        .arg("-shutdown")
        .spawn();

    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if list_box_pids(&start, &name).is_empty() {
            tracing::info!("stop_box: box {} idle after graceful", name);
            if let Ok(mut m) = launch_times().lock() {
                m.remove(&name);
            }
            return Ok(());
        }
    }

    tracing::warn!("stop_box: graceful timed out; terminating box {}", name);

    // `Start.exe /terminate` is unreliable here: the same Start.exe instances
    // may themselves be stuck inside the box, so the call returns before the
    // processes are gone (or never returns). Terminate the box's PIDs directly
    // and then re-check.
    let pids = list_box_pids(&start, &name);
    if !pids.is_empty() {
        terminate_pids(&pids);
    }
    // Also ask Sandboxie itself, in case some processes are not visible to us.
    // No creation flags: Start.exe needs our stdio handles or it exits without
    // doing anything (which is what produced '服务器终结点无法关闭' and the
    // stuck single-threaded Start.exe zombies that then blocked the next launch).
    let _ = Command::new(&start)
        .arg(format!("/box:{name}"))
        .arg("/terminate")
        .spawn();

    // Wait for the box to actually drain, then report honestly.
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if list_box_pids(&start, &name).is_empty() {
            if let Ok(mut m) = launch_times().lock() {
                m.remove(&name);
            }
            return Ok(());
        }
    }

    let left = list_box_pids(&start, &name);
    Err(AppError::Process(format!(
        "SANDBOX_STOP_FAILED: {} process(es) still running in '{}' (pids: {}). \
         Open Sandman and terminate the box manually.",
        left.len(),
        name,
        left.iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

/// Terminate a set of PIDs owned by the box. Best effort: processes that
/// exit on their own between enumeration and termination are not an error.
fn terminate_pids(pids: &[u32]) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    for pid in pids {
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, *pid) {
                if !h.is_invalid() {
                    let _ = TerminateProcess(h, 1);
                    let _ = CloseHandle(h);
                }
            }
        }
    }
}

/// Send `-applaunch <appid>` into the running sandboxed Steam after a small
/// delay. Spawned on a background thread so the caller can return immediately.
pub fn spawn_applaunch_in_box(info: &SandboxieInfo, main: &MainSteamInfo, login: &str, appid: u32) {
    let Some(start) = info.start_exe.clone() else {
        return;
    };
    let steam = main.steam_exe.clone();
    let name = resolved_box_name(info, login);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(2500));
        let _ = Command::new(&start)
            .arg(format!("/box:{name}"))
            .arg(&steam)
            .arg("-applaunch")
            .arg(appid.to_string())
            .status();
    });
}

pub fn remove_box(info: &SandboxieInfo, login: &str) -> AppResult<()> {
    let name = resolved_box_name(info, login);
    if let Some(start) = &info.start_exe {
        let _ = Command::new(start)
            .arg(format!("/box:{name}"))
            .arg("delete_sandbox_silent")
            .status();
    }
    if let Some(ini) = ini_path(info) {
        if let Ok(mut config) = crate::sandbox_config::Ini::read(&ini) {
            let txt = &config.text;
            let header = format!("[{name}]");
            if let Some(start_idx) = txt.find(&header) {
                let rest = &txt[start_idx..];
                // section ends at next "[" at line start
                let end_off = rest[1..]
                    .find("\n[")
                    .map(|i| start_idx + 1 + i + 1)
                    .unwrap_or(txt.len());
                let mut new = String::with_capacity(txt.len());
                new.push_str(&txt[..start_idx]);
                if end_off < txt.len() {
                    new.push_str(&txt[end_off..]);
                }
                config.text = new;
                config.save(&ini)?;
            }
        }
    }
    Ok(())
}

