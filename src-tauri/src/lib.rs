//! NIMVORO: launcher for the NIMVORO utility suite.
//!
//! - `catalog`   - what can be installed (catalog.json -> nimvoro.json -> GitHub Releases);
//! - `install`   - install, update and uninstall;
//! - `shortcuts` - Start-menu / desktop `.lnk` files (Windows) and `.desktop` entries (Linux);
//! - `platform`  - Windows/Linux/macOS differences that need no system access (manifest fields, self-update mode, `.desktop` text);
//! - `updater`   - self-update of the launcher through the signed Tauri updater;
//! - `store`     - settings and the list of installed tools.
//!
//! Errors returned to the UI are codes (`E_...[:arg|arg]`); the frontend translates them (`src/i18n.ts`).

pub mod catalog;
mod install;
pub mod platform;
mod shortcuts;
mod store;
pub mod updater;

use catalog::Release;
pub use catalog::Tool;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use store::{Installed, Settings};
pub use store::Settings as LauncherSettings;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

pub use install::{extract, running_in, safe_relative, write_marker};
pub use shortcuts::{create as create_shortcut, start_menu_lnk};

#[derive(Default)]
struct AppState {
    settings: Mutex<Settings>,
    installed: Mutex<HashMap<String, Installed>>,
    tools: Mutex<Vec<Tool>>,
    /// Tools that are being installed or removed right now.
    busy: Mutex<HashSet<String>>,
    /// `--update <id>` from the command line at startup: the frontend picks it up once the catalog is loaded.
    pending_update: Mutex<Option<String>>,
    /// Version of this launcher (from `tauri.conf.json`, the one the updater compares with).
    version: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolView {
    #[serde(flatten)]
    tool: Tool,
    installed: Option<Installed>,
    /// Folder the tool will be installed into (or is installed in).
    target_dir: String,
    update_available: bool,
    busy: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    tools: Vec<ToolView>,
    settings: Settings,
    launcher_version: String,
    data_dir: String,
    /// `windows`, `linux` or `macos`.
    platform: String,
    /// Where icons and screenshots are loaded from (GitHub raw, or the local mirror in tests).
    raw_base: String,
}

/// Answer of the launcher update check.
#[derive(Serialize)]
struct LauncherUpdate {
    #[serde(flatten)]
    release: Release,
    /// `updater` (signed in-app update) or `page` (only open the release page).
    mode: &'static str,
}

/// `true` if `candidate` is newer than `current` (semver without pre-release).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches(['v', 'V'])
            .split(['-', '+'])
            .next()
            .unwrap_or_default()
            .split('.')
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parse(candidate), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

fn view(st: &AppState) -> View {
    let settings = st.settings.lock().unwrap().clone();
    let installed = st.installed.lock().unwrap().clone();
    let busy = st.busy.lock().unwrap().clone();
    // Only tools that are in the catalog get a card; records of retired tools (e.g. "transluent") stay on disk but are not shown.
    let tools = st
        .tools
        .lock()
        .unwrap()
        .iter()
        .filter(|t| !catalog::RETIRED_IDS.contains(&t.id.as_str()))
        // Tools without support for this platform are not shown at all.
        .filter(|t| platform::supports(&t.manifest, platform::OS))
        .map(|t| {
            let inst = installed.get(&t.id).cloned();
            let update_available = match (&inst, &t.release) {
                (Some(i), Some(r)) => r.asset_url.is_some() && is_newer(&r.version, &i.version),
                _ => false,
            };
            let target_dir = match &inst {
                Some(i) => i.dir.clone(),
                None => install::target_dir(t, &settings).display().to_string(),
            };
            ToolView { tool: t.clone(), installed: inst, target_dir, update_available, busy: busy.contains(&t.id) }
        })
        .collect();
    View {
        tools,
        settings,
        launcher_version: st.version.clone(),
        data_dir: store::data_dir().display().to_string(),
        platform: platform::OS.into(),
        raw_base: catalog::raw_base(),
    }
}

fn find_tool(st: &AppState, id: &str) -> Result<Tool, String> {
    st.tools.lock().unwrap().iter().find(|t| t.id == id).cloned().ok_or_else(|| format!("E_TOOL_NOT_FOUND:{id}"))
}

fn installed_of(st: &AppState, id: &str) -> Result<Installed, String> {
    st.installed.lock().unwrap().get(id).cloned().ok_or_else(|| "E_NOT_INSTALLED".into())
}

/// Clears the "busy" mark on any exit from the command.
struct BusyGuard<'a>(&'a AppState, String);
impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.busy.lock().unwrap().remove(&self.1);
    }
}

fn mark_busy<'a>(st: &'a AppState, id: &str) -> Result<BusyGuard<'a>, String> {
    if !st.busy.lock().unwrap().insert(id.to_string()) {
        return Err("E_BUSY".into());
    }
    Ok(BusyGuard(st, id.to_string()))
}

// ───────────────────────── commands ─────────────────────────

#[tauri::command]
fn get_view(st: State<'_, AppState>) -> View {
    view(&st)
}

/// Replaces the release of `tool` with the full one from the API (also in the in-memory list and the cache).
async fn refresh_release(st: &AppState, mut tool: Tool) -> Result<Tool, String> {
    let rel = catalog::full_release(&tool).await?;
    catalog::remember_release(&tool.id, &rel);
    tool.release = Some(rel.clone());
    if let Some(t) = st.tools.lock().unwrap().iter_mut().find(|t| t.id == tool.id) {
        t.release = Some(rel);
    }
    Ok(tool)
}

/// Loads the catalog. `refresh = true` goes to GitHub for fresh versions.
#[tauri::command]
async fn load_catalog(refresh: bool, st: State<'_, AppState>) -> Result<View, String> {
    let tools = catalog::load(refresh).await;
    *st.tools.lock().unwrap() = tools;
    *st.installed.lock().unwrap() = store::load_installed();
    restore_shortcuts(&st).await;
    Ok(view(&st))
}

/// Creates Start-menu shortcuts that are missing for installed tools (also for tools installed by 1.0.0).
async fn restore_shortcuts(st: &AppState) {
    let tools = st.tools.lock().unwrap().clone();
    let installed = st.installed.lock().unwrap().clone();
    let updated = tokio::task::spawn_blocking(move || {
        let mut updated = installed.clone();
        let mut changed = false;
        for t in &tools {
            let Some(inst) = installed.get(&t.id) else { continue };
            let list = shortcuts::ensure(&t.id, &t.name(), inst, false, &inst.shortcuts);
            if list != inst.shortcuts {
                if let Some(u) = updated.get_mut(&t.id) {
                    u.shortcuts = list;
                }
                changed = true;
            }
        }
        changed.then_some(updated)
    })
    .await
    .ok()
    .flatten();
    if let Some(map) = updated {
        // Merge by id so a concurrent install is not lost.
        let mut cur = st.installed.lock().unwrap();
        for (id, inst) in map {
            if let Some(c) = cur.get_mut(&id) {
                c.shortcuts = inst.shortcuts;
            }
        }
        let _ = store::save_installed(&cur);
    }
}

/// `dest` is the exact folder chosen in the install dialog (first install only); `desktop_shortcut` is its checkbox.
#[tauri::command]
async fn install_tool(
    id: String,
    close_running: bool,
    dest: Option<String>,
    desktop_shortcut: Option<bool>,
    on_progress: Channel<install::Progress>,
    st: State<'_, AppState>,
) -> Result<View, String> {
    let mut tool = find_tool(&st, &id)?;
    let _busy = mark_busy(&st, &id)?;
    // A release known only by its tag (the API was limited when the list loaded) needs its checksum before installing.
    let mut fresh = false;
    if tool.release.as_ref().is_some_and(|r| r.partial) {
        tool = refresh_release(&st, tool).await?;
        fresh = true;
    }
    let prev = st.installed.lock().unwrap().get(&id).cloned();
    if prev.is_none() {
        if let Some(flag) = desktop_shortcut {
            let mut s = st.settings.lock().unwrap();
            if s.desktop_shortcut != flag {
                s.desktop_shortcut = flag;
                let _ = store::save_settings(&s);
            }
        }
    }
    let settings = st.settings.lock().unwrap().clone();
    let opts = install::InstallOpts {
        dest: dest.filter(|d| !d.trim().is_empty()).map(PathBuf::from),
        desktop_shortcut: desktop_shortcut.unwrap_or(settings.desktop_shortcut),
        close_running,
        language: settings.language.clone(),
    };
    let mut result = install::install(&tool, &settings, prev.as_ref(), opts.clone(), &on_progress).await;
    // A file re-released under the same tag: the cached checksum is stale. Read the release once more and compare.
    if matches!(&result, Err(e) if e == "E_CHECKSUM") && !fresh {
        let old = tool.release.as_ref().and_then(|r| r.digest.clone());
        if let Ok(newer) = refresh_release(&st, tool.clone()).await {
            if newer.release.as_ref().and_then(|r| r.digest.clone()) != old {
                result = install::install(&newer, &settings, prev.as_ref(), opts, &on_progress).await;
            }
        }
    }
    let inst = result?;
    {
        let mut map = st.installed.lock().unwrap();
        map.insert(id, inst);
        store::save_installed(&map).map_err(|e| e.to_string())?;
    }
    drop(_busy);
    Ok(view(&st))
}

#[tauri::command]
async fn uninstall_tool(id: String, close_running: bool, st: State<'_, AppState>) -> Result<View, String> {
    let inst = installed_of(&st, &id)?;
    let name = find_tool(&st, &id).map(|t| t.name()).unwrap_or_else(|_| id.clone());
    let _busy = mark_busy(&st, &id)?;
    install::uninstall(&inst, &id, &name, close_running).await?;
    {
        let mut map = st.installed.lock().unwrap();
        map.remove(&id);
        store::save_installed(&map).map_err(|e| e.to_string())?;
    }
    {
        // Removing a program unpins it.
        let mut s = st.settings.lock().unwrap();
        if s.set_pinned(&id, false) {
            let _ = store::save_settings(&s);
        }
    }
    drop(_busy);
    Ok(view(&st))
}

/// Windows: launches through the shell so tools that need administrator rights get their UAC prompt.
/// Linux: starts the binary directly, detached, without the launcher's AppImage environment.
#[tauri::command]
fn launch_tool(id: String, app: AppHandle, st: State<'_, AppState>) -> Result<(), String> {
    let inst = installed_of(&st, &id)?;
    let exe = PathBuf::from(&inst.dir).join(&inst.exe);
    #[cfg(unix)]
    {
        let _ = &app;
        platform::spawn_detached(&exe, &[], Path::new(&inst.dir)).map_err(|e| format!("E_LAUNCH:{e}"))
    }
    #[cfg(not(unix))]
    {
        app.opener().open_path(exe.display().to_string(), None::<&str>).map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn open_tool_dir(id: String, app: AppHandle, st: State<'_, AppState>) -> Result<(), String> {
    let inst = installed_of(&st, &id)?;
    let exe = PathBuf::from(&inst.dir).join(&inst.exe);
    // File managers on Linux may not implement "reveal"; opening the folder is the fallback.
    app.opener()
        .reveal_item_in_dir(&exe)
        .or_else(|e| app.opener().open_path(inst.dir.clone(), None::<&str>).map_err(|_| e))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_path(path: String, app: AppHandle) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let _ = std::fs::create_dir_all(&p);
    app.opener().open_path(p.display().to_string(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_url(url: String, app: AppHandle) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("E_HTTPS_ONLY".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(settings: Settings, st: State<'_, AppState>) -> Result<View, String> {
    let mut settings = settings.sanitized();
    // Pins have their own command: a stale copy of the settings must not overwrite them.
    let mut guard = st.settings.lock().unwrap();
    settings.pinned = guard.pinned.clone();
    store::save_settings(&settings).map_err(|e| e.to_string())?;
    *guard = settings;
    drop(guard);
    Ok(view(&st))
}

#[tauri::command]
fn set_pinned(id: String, pinned: bool, st: State<'_, AppState>) -> Result<View, String> {
    {
        let mut s = st.settings.lock().unwrap();
        if s.set_pinned(&id, pinned) {
            store::save_settings(&s).map_err(|e| e.to_string())?;
        }
    }
    Ok(view(&st))
}

#[tauri::command]
fn take_pending_update(st: State<'_, AppState>) -> Option<String> {
    st.pending_update.lock().unwrap().take()
}

/// New version of the launcher itself, if any, and how it can be applied on this system.
#[tauri::command]
async fn launcher_update_check(st: State<'_, AppState>) -> Result<Option<LauncherUpdate>, String> {
    // The tag comes from the `releases/latest` redirect: no API call (the 60 per hour limit is not touched).
    // The rest of the release (files, checksums) is not needed here: the updater plugin reads `latest.json` itself.
    let Some(tag) = catalog::latest_tag(catalog::LAUNCHER_REPO).await? else { return Ok(None) };
    let rel = catalog::release_from_tag(catalog::LAUNCHER_REPO, &tag, None);
    let newer = is_newer(&rel.version, &st.version);
    Ok(newer.then(|| LauncherUpdate { release: rel, mode: platform::current_update_mode().as_str() }))
}

/// `updater` mode: downloads the signed installer, checks the signature and installs it without any wizard.
/// Windows: the installer closes this process and starts the new version. Linux and macOS: the file is replaced, then the app restarts.
/// `page` mode (a deb without `pkexec`): opens the release page.
#[tauri::command]
async fn launcher_update_apply(on_progress: Channel<install::Progress>, app: AppHandle, st: State<'_, AppState>) -> Result<(), String> {
    let LauncherUpdate { release: rel, mode } = launcher_update_check(st).await?.ok_or("E_NO_UPDATE")?;
    if mode == platform::UpdateMode::ReleasePage.as_str() {
        return app.opener().open_url(rel.url, None::<&str>).map_err(|e| e.to_string());
    }
    updater::install(&app, &on_progress).await?;
    // Windows never gets here: the installer ends this process. Linux and macOS: start the new file once this process is gone.
    let _ = on_progress.send(install::Progress::Done { version: rel.version.clone() });
    #[cfg(unix)]
    {
        let target = platform::appimage_path().or_else(|| std::env::current_exe().ok()).ok_or("E_NO_UPDATE")?;
        relaunch(&target);
        app.exit(0);
        // `exit` can leave the process hanging on some systems; the new instance is waiting for this one to go.
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            std::process::exit(0);
        });
    }
    Ok(())
}

/// Starts the launcher again after this process has exited (a running instance would swallow the new one: single instance).
#[cfg(unix)]
fn relaunch(path: &Path) {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("sh");
    // The current folder may be inside the AppImage mount, which disappears when this process exits.
    cmd.current_dir(dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")));
    // Wait (at most 10 s) until this process is gone, then start the new file.
    let script = "i=0; while kill -0 \"$1\" 2>/dev/null && [ $i -lt 50 ]; do sleep 0.2; i=$((i+1)); done; exec \"$0\"";
    cmd.arg("-c").arg(script).arg(path).arg(std::process::id().to_string()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    platform::apply_clean_env(&mut cmd);
    let _ = cmd.spawn();
}

fn update_arg(args: &[String]) -> Option<String> {
    args.iter().position(|a| a == "--update").and_then(|i| args.get(i + 1)).cloned()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    let state = AppState {
        settings: Mutex::new(store::load_settings()),
        installed: Mutex::new(store::load_installed()),
        pending_update: Mutex::new(update_arg(&std::env::args().collect::<Vec<_>>())),
        version: context.package_info().version.to_string(),
        ..Default::default()
    };
    tauri::Builder::default()
        // A second launch (including `NIMVORO.exe --update <id>` from a tool) is forwarded to the already open window.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            if let Some(id) = update_arg(&argv) {
                let _ = app.emit("update-request", id);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .setup(|_app| {
            store::write_launcher_path();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_view,
            load_catalog,
            install_tool,
            uninstall_tool,
            launch_tool,
            open_tool_dir,
            open_path,
            open_url,
            save_settings,
            set_pinned,
            take_pending_update,
            launcher_update_check,
            launcher_update_apply,
        ])
        .run(context)
        .expect("error while running NIMVORO");
}
