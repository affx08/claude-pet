#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod bridge;
mod hooks;
mod server;

use bridge::Sessions;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, thread};
use tauri::image::Image;
use tauri::menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry};

const BASE_W: f64 = 240.0; // wide enough for "project · step" in the bubble
const BASE_H: f64 = 210.0;
const CARD_W: f64 = 390.0;
const TRICKS: [&str; 12] = ["yawn", "stretch", "exercise", "squats", "spin", "dance", "wave", "excited", "look", "walk", "backflip", "sneeze"];
const SIZES: [(&str, f64); 4] = [("Small", 0.8), ("Medium", 1.0), ("Large", 1.3), ("Huge", 1.7)];
const HIDE_FOR: [(&str, u64); 4] = [("15 minutes", 15), ("30 minutes", 30), ("1 hour", 60), ("2 hours", 120)];

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
struct Cfg {
    gravity: bool,
    answer_in_pet: bool,
    sound: bool,
    size: f64,
    x: Option<f64>,
    y: Option<f64>,
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg { gravity: true, answer_in_pet: true, sound: true, size: 1.0, x: None, y: None }
    }
}

struct Prompt {
    id: u64,
    event: String,
    ev: Value,
    key: String,
    tx: mpsc::Sender<Option<Value>>,
}

#[derive(Default)]
struct Shared {
    sessions: Sessions,
    queue: Vec<Prompt>,
    deferred: HashSet<String>, // questions you chose to answer in the terminal
    cfg: Cfg,
    next_id: u64,
    selected: Option<u64>, // the card tab you picked; defaults to the oldest question
    hide_gen: u64,          // bumps on every hide/show so an old hide timer can't reappear the pet
    hidden_until: Option<Option<u64>>, // Some(None) = hidden until you bring it back
}

fn lock(app: &AppHandle) -> MutexGuard<'_, Shared> {
    app.state::<Mutex<Shared>>().inner().lock().unwrap_or_else(|e| e.into_inner())
}
fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn title(s: &str) -> String {
    s[..1].to_uppercase() + &s[1..]
}

// ---------- config ----------
fn cfg_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("config.json"))
}
fn load_cfg(app: &AppHandle) -> Cfg {
    cfg_path(app).and_then(|p| fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_cfg(app: &AppHandle) {
    let cfg = lock(app).cfg.clone();
    if let Some(p) = cfg_path(app) {
        let _ = fs::create_dir_all(p.parent().unwrap());
        let _ = fs::write(p, serde_json::to_string_pretty(&cfg).unwrap());
    }
    let _ = app.emit("cfg", cfg);
}

// ---------- mood ----------
fn project_of(ev: &Value) -> String {
    ev["cwd"].as_str().and_then(|c| std::path::Path::new(c).file_name()).and_then(|f| f.to_str()).unwrap_or("").to_string()
}

fn mood(app: &AppHandle) -> Value {
    let g = lock(app);
    let asking: Vec<String> = g.queue.iter().filter_map(|p| p.ev["session_id"].as_str().map(String::from)).collect();
    let mut m = serde_json::to_value(g.sessions.summary(now_ms(), &asking)).unwrap();
    // let the project list jump straight to a project's waiting question
    if let Some(list) = m["list"].as_array_mut() {
        for item in list {
            if let Some(q) = g.queue.iter().find(|q| q.ev["session_id"] == item["id"]) {
                item["promptId"] = json!(q.id);
            }
        }
    }
    match g.queue.len() {
        0 => {}
        1 => (m["state"], m["label"]) = (json!("prompt"), json!("I need your input!")),
        n => (m["state"], m["label"]) = (json!("prompt"), json!(format!("{n} things need you!"))),
    }
    m
}
fn push_mood(app: &AppHandle) {
    let _ = app.emit("mood", mood(app));
}

// ---------- hooks -> pet ----------
fn on_hook(app: &AppHandle, event: &str, ev: Value) -> Option<server::Waiter> {
    let mut g = lock(app);
    if let Some(fx) = g.sessions.event(event, &ev, now_ms()) {
        let _ = app.emit("fx", fx);
    }
    let tool = ev["tool_name"].as_str().unwrap_or("");
    let key = format!("{}{}", ev["session_id"].as_str().unwrap_or(""), ev["tool_input"]);
    let wants = g.cfg.answer_in_pet
        && ((event == "PreToolUse" && tool == "AskUserQuestion") || (event == "PermissionRequest" && !g.deferred.remove(&key)));
    if !wants {
        drop(g);
        push_mood(app);
        return None;
    }
    let (tx, rx) = mpsc::channel();
    g.next_id += 1;
    let id = g.next_id;
    g.queue.push(Prompt { id, event: event.into(), ev, key, tx });
    drop(g);
    let _ = app.emit("fx", "alert");
    show_card(app);
    push_mood(app);
    Some((id, rx))
}

fn cancel(app: &AppHandle, id: u64) {
    lock(app).queue.retain(|p| p.id != id);
    show_card(app);
    push_mood(app);
}

// ---------- prompt card ----------
fn current_prompt_value(app: &AppHandle) -> Value {
    let g = lock(app);
    let Some(p) = g.selected.and_then(|id| g.queue.iter().find(|p| p.id == id)).or(g.queue.first()) else { return Value::Null };
    // one tab per waiting question, so several projects can be answered in any order
    let tabs: Vec<Value> = g.queue.iter().map(|q| json!({ "id": q.id, "project": project_of(&q.ev), "kind": bridge::kind_of(&q.ev), "tool": q.ev["tool_name"] })).collect();
    json!({
        "id": p.id, "kind": bridge::kind_of(&p.ev), "tool": p.ev["tool_name"], "input": p.ev["tool_input"],
        "canAlways": p.ev["permission_suggestions"].as_array().is_some_and(|a| !a.is_empty()),
        "project": project_of(&p.ev), "total": g.queue.len(), "tabs": tabs,
    })
}

fn card_pos(app: &AppHandle, cw: f64, ch: f64) -> Option<(f64, f64)> {
    let pet = app.get_webview_window("pet")?;
    let s = pet.scale_factor().ok()?;
    let p = pet.outer_position().ok()?.to_logical::<f64>(s);
    let z = pet.outer_size().ok()?.to_logical::<f64>(s);
    let (wx, wy, ww, wh) = work_area(&pet)?;
    let mut x = if p.x + z.width / 2.0 > wx + ww / 2.0 { p.x - cw + z.width * 0.2 } else { p.x + z.width * 0.8 };
    let mut y = p.y + z.height - ch;
    x = x.min(wx + ww - cw - 8.0).max(wx + 8.0);
    y = y.min(wy + wh - ch - 8.0).max(wy + 8.0);
    Some((x, y))
}

fn place(app: &AppHandle, label: &str) {
    let Some(w) = app.get_webview_window(label) else { return };
    let Ok(s) = w.scale_factor() else { return };
    let Ok(z) = w.outer_size().map(|z| z.to_logical::<f64>(s)) else { return };
    if let Some((x, y)) = card_pos(app, z.width, z.height) {
        let _ = w.set_position(LogicalPosition::new(x, y));
    }
}
fn place_card(app: &AppHandle) {
    place(app, "card");
    place(app, "panel");
}

/// A frameless card window next to the pet (the prompt card and the project list).
fn float_window(app: &AppHandle, label: &str, url: &str, focus: bool) {
    let (x, y) = card_pos(app, CARD_W, 320.0).unwrap_or((100.0, 100.0));
    let built = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title("Claude Pet")
        .inner_size(CARD_W, 320.0)
        .position(x, y)
        .transparent(true)
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .focused(focus)
        .accept_first_mouse(true)
        .visible(!cfg!(target_os = "linux")) // Linux: shown by make_overlay once it's typed as a utility window
        .build();
    match built {
        Ok(w) => make_overlay(&w, focus),
        Err(e) => eprintln!("Claude Pet: {label} window failed: {e}"),
    }
}

/// Clawd's windows are overlays, not apps: keep them out of Alt+Tab, Win+Tab, KDE/GNOME task
/// switchers and Mission Control. `skip_taskbar` alone only hides the taskbar button.
fn make_overlay(w: &WebviewWindow, focus: bool) {
    let win = w.clone();
    // GTK and AppKit must be touched on the main thread; the card is often created from the hook server thread
    let _ = w.run_on_main_thread(move || {
        #[cfg(target_os = "linux")]
        if let Ok(g) = win.gtk_window() {
            use gtk::prelude::*;
            // a utility window: no task switcher, no taskbar, no pager, and it can still take keyboard focus
            g.set_type_hint(gtk::gdk::WindowTypeHint::Utility);
            g.set_skip_taskbar_hint(true);
            g.set_skip_pager_hint(true);
            g.set_focus_on_map(focus);
            let _ = win.show();
        }
        #[cfg(target_os = "windows")]
        if let Ok(h) = win.hwnd() {
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW};
            // a tool window never appears in Alt+Tab or Win+Tab
            unsafe {
                let h = h.0 as _;
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
                SetWindowLongPtrW(h, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize));
            }
        }
        #[cfg(target_os = "macos")]
        if let Ok(ns) = win.ns_window() {
            use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior as B};
            // stays put in Mission Control, skips window cycling, rides along on every Space and over full-screen apps
            let ns = unsafe { &*(ns as *const NSWindow) };
            #[allow(unused_unsafe)]
            unsafe { ns.setCollectionBehavior(B::CanJoinAllSpaces | B::Stationary | B::IgnoresCycle | B::FullScreenAuxiliary) };
        }
        let _ = (&win, focus);
    });
}

fn show_card(app: &AppHandle) {
    let empty = lock(app).queue.is_empty();
    let card = app.get_webview_window("card");
    match (empty, card) {
        (true, Some(c)) => {
            let _ = c.destroy();
        }
        (true, None) => {}
        (false, Some(_)) => {
            let _ = app.emit("prompt", current_prompt_value(app));
        }
        (false, None) => float_window(app, "card", "prompt.html", false), // never steal your keystrokes
    }
}

// ---------- commands ----------
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bounds {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    floor: f64,
    top: f64,
    min_x: f64,
    max_x: f64,
}

fn work_area(w: &WebviewWindow) -> Option<(f64, f64, f64, f64)> {
    let m = w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten())?;
    let (a, s) = (m.work_area(), m.scale_factor());
    Some((a.position.x as f64 / s, a.position.y as f64 / s, a.size.width as f64 / s, a.size.height as f64 / s))
}

#[tauri::command]
fn hello(app: AppHandle) -> Value {
    let cfg = lock(&app).cfg.clone();
    json!({ "cfg": cfg, "mood": mood(&app) })
}

#[tauri::command]
fn bounds(window: WebviewWindow) -> Result<Bounds, String> {
    let s = window.scale_factor().map_err(err)?;
    let p = window.outer_position().map_err(err)?.to_logical::<f64>(s);
    let z = window.outer_size().map_err(err)?.to_logical::<f64>(s);
    let (wx, wy, ww, wh) = work_area(&window).ok_or("no monitor")?;
    // the pet is drawn bottom-middle of its window, so the window may hang off the sides a bit
    let slack = (z.width * 0.25).round();
    Ok(Bounds {
        x: p.x, y: p.y, w: z.width, h: z.height,
        floor: wy + wh - z.height, top: wy - (z.height * 0.4).round(),
        min_x: wx - slack, max_x: wx + ww - z.width + slack,
    })
}

#[tauri::command]
fn move_to(window: WebviewWindow, x: f64, y: f64) {
    if x.is_finite() && y.is_finite() {
        let _ = window.set_position(LogicalPosition::new(x, y));
    }
}

#[tauri::command]
fn rest(app: AppHandle, window: WebviewWindow) {
    if let (Ok(s), Ok(p)) = (window.scale_factor(), window.outer_position()) {
        let p = p.to_logical::<f64>(s);
        let mut g = lock(&app);
        (g.cfg.x, g.cfg.y) = (Some(p.x), Some(p.y));
    }
    save_cfg(&app);
    place_card(&app);
}

#[tauri::command]
fn ignore(window: WebviewWindow, on: bool) {
    let _ = window.set_ignore_cursor_events(on);
}

#[tauri::command]
fn menu(app: AppHandle, window: WebviewWindow) {
    if let Ok(m) = build_menu(&app) {
        let _ = window.popup_menu(&m);
    }
}

/// Bring the prompt card forward, optionally switching to one project's question.
#[tauri::command]
fn open_card(app: AppHandle, id: Option<u64>) {
    if id.is_some() {
        lock(&app).selected = id;
        let _ = app.emit("prompt", current_prompt_value(&app));
    }
    if let Some(c) = app.get_webview_window("card") {
        let _ = c.show();
        let _ = c.set_focus();
    }
}

/// Switch the card to another waiting question (its tabs).
#[tauri::command]
fn select_prompt(app: AppHandle, id: u64) {
    lock(&app).selected = Some(id);
    let _ = app.emit("prompt", current_prompt_value(&app));
}

// async so building the window can't deadlock on Windows
#[tauri::command]
async fn open_panel(app: AppHandle) {
    match app.get_webview_window("panel") {
        Some(p) => { let _ = p.close(); } // clicking again toggles it shut
        None => float_window(&app, "panel", "sessions.html", true),
    }
}

#[tauri::command]
async fn close_panel(app: AppHandle) {
    if let Some(p) = app.get_webview_window("panel") {
        let _ = p.close();
    }
}

/// Card-style windows report their content height; we size and re-anchor them next to the pet.
#[tauri::command]
fn card_size(app: AppHandle, window: WebviewWindow, h: f64) {
    let max = work_area(&window).map(|a| a.3 - 16.0).unwrap_or(700.0);
    if h.is_finite() {
        let _ = window.set_size(LogicalSize::new(CARD_W, h.min(max).max(60.0)));
        place(&app, window.label());
    }
}

#[tauri::command]
fn current_prompt(app: AppHandle) -> Value {
    current_prompt_value(&app)
}

// async: runs off the main thread, so closing the card window can't deadlock on Windows
#[tauri::command]
async fn card_answer(app: AppHandle, r: Value) {
    let id = r["id"].as_u64().unwrap_or(0);
    let it = {
        let mut g = lock(&app);
        let Some(i) = g.queue.iter().position(|p| p.id == id) else { return };
        let it = g.queue.remove(i);
        if g.selected == Some(id) {
            g.selected = None;
        }
        if r["action"] == "terminal" && it.event == "PreToolUse" {
            g.deferred.insert(it.key.clone());
        }
        it
    };
    let _ = it.tx.send(bridge::build_reply(&it.event, &it.ev, &r));
    let fx = match r["action"].as_str() {
        Some("deny") => "sad",
        Some("terminal") => "shrug",
        _ => "happy",
    };
    let _ = app.emit("fx", fx);
    show_card(&app);
    push_mood(&app);
}

// ---------- menu / tray ----------
#[cfg(target_os = "linux")]
fn autostart_file() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    std::path::PathBuf::from(home).join(".config/autostart/claude-pet.desktop")
}

fn login_on(_app: &AppHandle) -> bool {
    #[cfg(target_os = "linux")]
    return autostart_file().exists();
    #[cfg(not(target_os = "linux"))]
    {
        use tauri_plugin_autostart::ManagerExt;
        _app.autolaunch().is_enabled().unwrap_or(false)
    }
}

fn set_login(_app: &AppHandle, on: bool) {
    #[cfg(target_os = "linux")]
    {
        let f = autostart_file();
        if !on {
            let _ = fs::remove_file(f);
            return;
        }
        // an AppImage runs from a temp mount; $APPIMAGE is the real file
        let exe = std::env::var("APPIMAGE").ok().or_else(|| std::env::current_exe().ok().map(|p| p.display().to_string())).unwrap_or_default();
        let _ = fs::create_dir_all(f.parent().unwrap());
        let _ = fs::write(f, format!("[Desktop Entry]\nType=Application\nName=Claude Pet\nExec=\"{exe}\"\nX-GNOME-Autostart-enabled=true\n"));
    }
    #[cfg(not(target_os = "linux"))]
    {
        use tauri_plugin_autostart::ManagerExt;
        let a = _app.autolaunch();
        let _ = if on { a.enable() } else { a.disable() };
    }
}

fn open_path(p: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let cmd = ("explorer", vec![p.as_os_str().to_owned()]);
    #[cfg(target_os = "macos")]
    let cmd = ("open", vec!["-t".into(), p.as_os_str().to_owned()]);
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = ("xdg-open", vec![p.as_os_str().to_owned()]);
    let _ = std::process::Command::new(cmd.0).args(cmd.1).spawn();
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let m = mood(app);
    let cfg = lock(app).cfg.clone();
    let hooked = hooks::installed(&hooks::settings_file());
    let working = m["working"].as_u64().unwrap_or(0);
    let status = if working > 0 {
        format!("Working in {working} session{}", if working > 1 { "s" } else { "" })
    } else {
        format!("Claude is {}", m["state"].as_str().unwrap_or("idle"))
    };
    let mut tricks = SubmenuBuilder::new(app, "Do a trick");
    for t in TRICKS {
        tricks = tricks.text(format!("trick:{t}"), title(t));
    }
    let mut sizes = SubmenuBuilder::new(app, "Size");
    for (l, s) in SIZES {
        sizes = sizes.item(&CheckMenuItemBuilder::with_id(format!("size:{s}"), l).checked((cfg.size - s).abs() < 0.01).build(app)?);
    }
    let chk = |id: &str, text: &str, on: bool| CheckMenuItemBuilder::with_id(id, text).checked(on).build(app);
    let mut b = MenuBuilder::new(app).item(&MenuItemBuilder::with_id("status", status).enabled(false).build(app)?);
    let hidden = lock(app).hidden_until;
    if let Some(until) = hidden {
        b = b.text("show", "Show Clawd");
        if let Some(t) = until {
            let mins = t.saturating_sub(now_ms()).div_ceil(60_000);
            b = b.item(&MenuItemBuilder::with_id("hidden", format!("Comes back in {mins} min")).enabled(false).build(app)?);
        }
    }
    if m["sessions"].as_u64().unwrap_or(0) > 0 {
        b = b.text("panel", "Show all projects…");
    }
    if !hooked {
        b = b.text("connect", "⚠ Connect to Claude Code…");
    }
    let mut hide = SubmenuBuilder::new(app, "Hide");
    for (l, mins) in HIDE_FOR {
        hide = hide.text(format!("hide:{mins}"), format!("For {l}"));
    }
    let hide = hide.separator().text("hide:0", "Until I bring it back").build()?;
    b.separator()
        .text("trick:happy", "Pet me")
        .item(&tricks.build()?)
        .text("trick:sleep", "Nap time")
        .text("trick:wake", "Wake up")
        .separator()
        .item(&chk("gravity", "Gravity & parachute", cfg.gravity)?)
        .item(&chk("answerInPet", "Answer Claude prompts in the pet", cfg.answer_in_pet)?)
        .item(&chk("sound", "Sounds", cfg.sound)?)
        .item(&sizes.build()?)
        .item(&chk("login", "Start at login", login_on(app))?)
        .separator()
        .text(if hooked { "disconnect" } else { "connect" }, if hooked { "Disconnect from Claude Code" } else { "Connect to Claude Code" })
        .text("settings", "Open Claude settings file")
        .separator()
        .item(&hide)
        .text("quit", "Quit Claude Pet")
        .build()
}

fn refresh_tray(app: &AppHandle) {
    if let (Some(t), Ok(m)) = (app.tray_by_id("main"), build_menu(app)) {
        let _ = t.set_menu(Some(m));
    }
}

fn resize(app: &AppHandle, s: f64) {
    lock(app).cfg.size = s;
    if let Some(w) = app.get_webview_window("pet") {
        if let (Ok(f), Ok(p), Ok(z)) = (w.scale_factor(), w.outer_position(), w.outer_size()) {
            let (p, z) = (p.to_logical::<f64>(f), z.to_logical::<f64>(f));
            let (nw, nh) = (BASE_W * s, BASE_H * s);
            let _ = w.set_size(LogicalSize::new(nw, nh));
            let _ = w.set_position(LogicalPosition::new(p.x + (z.width - nw) / 2.0, p.y + z.height - nh));
            let _ = w.set_zoom(s);
        }
    }
    save_cfg(app);
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "gravity" | "answerInPet" | "sound" => {
            {
                let mut g = lock(app);
                let c = &mut g.cfg;
                match id {
                    "gravity" => c.gravity = !c.gravity,
                    "answerInPet" => c.answer_in_pet = !c.answer_in_pet,
                    _ => c.sound = !c.sound,
                }
            }
            save_cfg(app);
        }
        "login" => set_login(app, !login_on(app)),
        "connect" => match hooks::install(&hooks::settings_file()) {
            Ok(()) => {
                let _ = app.emit("fx", "excited");
                let _ = app.emit("say", "Connected to Claude Code!");
            }
            Err(e) => {
                let _ = app.emit("say", "Couldn't edit Claude settings");
                eprintln!("Claude Pet: {e}");
            }
        },
        "disconnect" => {
            if let Err(e) = hooks::uninstall(&hooks::settings_file()) {
                eprintln!("Claude Pet: {e}");
            }
        }
        "settings" => open_path(&hooks::settings_file()),
        "show" => show_pet(app),
        "panel" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { open_panel(app).await });
        }
        h if h.starts_with("hide:") => hide_pet(app, h[5..].parse().ok().filter(|m| *m > 0)),
        "quit" => app.exit(0),
        t if t.starts_with("trick:") => {
            let _ = app.emit("trick", &t[6..]);
        }
        s if s.starts_with("size:") => {
            if let Ok(v) = s[5..].parse() {
                resize(app, v);
            }
        }
        _ => {}
    }
    refresh_tray(app);
}

/// Hide Clawd for `mins` minutes, or until you bring it back (tray menu, tray click, or opening the app again).
fn hide_pet(app: &AppHandle, mins: Option<u64>) {
    let gen = {
        let mut g = lock(app);
        g.hide_gen += 1;
        g.hidden_until = Some(mins.map(|m| now_ms() + m * 60_000));
        g.hide_gen
    };
    if let Some(w) = app.get_webview_window("pet") {
        let _ = w.hide();
    }
    if let Some(p) = app.get_webview_window("panel") {
        let _ = p.close();
    }
    if let Some(m) = mins {
        let app = app.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(m * 60));
            if lock(&app).hide_gen == gen {
                show_pet(&app); // only if nobody showed or re-hid it in the meantime
            }
        });
    }
}

fn show_pet(app: &AppHandle) {
    let was_hidden = {
        let mut g = lock(app);
        g.hide_gen += 1;
        g.hidden_until.take().is_some()
    };
    if let Some(w) = app.get_webview_window("pet") {
        let _ = w.show();
    }
    let _ = app.emit("trick", if was_hidden { "excited" } else { "wave" });
    refresh_tray(app);
}

fn create_pet(app: &AppHandle) -> tauri::Result<()> {
    let cfg = lock(app).cfg.clone();
    let (w, h) = (BASE_W * cfg.size, BASE_H * cfg.size);
    let mons = app.available_monitors().unwrap_or_default();
    let prim = app.primary_monitor().ok().flatten().or_else(|| mons.first().cloned());
    let home = prim.map(|m| {
        let (a, s) = (m.work_area(), m.scale_factor());
        (
            (a.position.x as f64 + a.size.width as f64) / s - w - 40.0,
            (a.position.y as f64 + a.size.height as f64) / s - h,
        )
    }).unwrap_or((200.0, 200.0));
    // reset if the saved spot is on a monitor that's no longer there
    let on_screen = |x: f64, y: f64| mons.iter().any(|m| {
        let (a, s) = (m.work_area(), m.scale_factor());
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let (ax, ay) = (a.position.x as f64 / s, a.position.y as f64 / s);
        cx >= ax && cy >= ay && cx <= ax + a.size.width as f64 / s && cy <= ay + a.size.height as f64 / s
    });
    let (x, y) = match (cfg.x, cfg.y) {
        (Some(x), Some(y)) if on_screen(x, y) => (x, y),
        _ => home,
    };
    let pet = WebviewWindowBuilder::new(app, "pet", WebviewUrl::App("pet.html".into()))
        .title("Claude Pet")
        .inner_size(w, h)
        .position(x, y)
        .transparent(true)
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .focused(false)
        .accept_first_mouse(true) // macOS: grab the pet on the first click
        .visible(!cfg!(target_os = "linux"))
        .build()?;
    let _ = pet.set_zoom(cfg.size);
    make_overlay(&pet, false);
    Ok(())
}

fn main() {
    // Native Wayland won't let apps place their own windows; XWayland lets the pet walk and fall.
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("GDK_BACKEND").is_none() && std::env::var_os("DISPLAY").is_some() {
            std::env::set_var("GDK_BACKEND", "x11");
        }
        // WEBKIT_DISABLE_DMABUF_RENDERER is left alone: forcing it on made the transparent window leave
        // trails (old bubbles, confetti smears) under XWayland. Set it yourself only if Clawd shows up as a blank box.
    }

    // opening the app again while it runs brings Clawd back
    let builder = tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, _, _| show_pet(app)));
    #[cfg(not(target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None));

    builder
        .manage(Mutex::new(Shared::default()))
        .invoke_handler(tauri::generate_handler![hello, bounds, move_to, rest, ignore, menu, open_card, select_prompt, open_panel, close_panel, card_size, current_prompt, card_answer])
        .on_menu_event(|app, e| on_menu(app, e.id().as_ref()))
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let handle = app.handle().clone();
            lock(&handle).cfg = load_cfg(&handle);

            let (h1, h2) = (handle.clone(), handle.clone());
            server::start(hooks::PORT, move |ev, v| on_hook(&h1, ev, v), move |id| cancel(&h2, id));

            create_pet(&handle)?;
            TrayIconBuilder::with_id("main")
                .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
                .tooltip("Claude Pet")
                .menu(&build_menu(&handle)?)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_pet(tray.app_handle());
                    }
                })
                .build(app)?;

            // eyes follow the cursor (8x a second, only when it moves); also refresh mood/tray now and then
            thread::spawn(move || {
                let (mut last, mut tick, mut menu_key) = ((f64::NAN, f64::NAN), 0u32, String::new());
                loop {
                    thread::sleep(Duration::from_millis(125));
                    tick += 1;
                    if tick % 40 == 0 {
                        push_mood(&handle);
                        let hidden = lock(&handle).hidden_until.map(|u| u.map(|t| t.saturating_sub(now_ms()) / 60_000));
                        let key = format!("{}{}{}{:?}", mood(&handle), serde_json::to_string(&lock(&handle).cfg).unwrap_or_default(), hooks::installed(&hooks::settings_file()), hidden);
                        if key != menu_key {
                            menu_key = key;
                            refresh_tray(&handle);
                        }
                    }
                    let Some(w) = handle.get_webview_window("pet") else { continue };
                    let Ok(c) = w.cursor_position() else { continue };
                    if (c.x, c.y) == last {
                        continue;
                    }
                    last = (c.x, c.y);
                    let (Ok(p), Ok(s)) = (w.outer_position(), w.scale_factor()) else { continue };
                    let z = lock(&handle).cfg.size * s;
                    let _ = handle.emit("cursor", json!({ "x": (c.x - p.x as f64) / z, "y": (c.y - p.y as f64) / z }));
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Claude Pet")
        .run(|_, e| {
            // closing windows shouldn't quit; only the Quit menu item does
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = e {
                api.prevent_exit();
            }
        });
}
