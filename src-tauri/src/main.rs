#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod credentials;

use api::UsageResponse;
use credentials::Credentials;
use std::sync::Mutex;
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

struct AppState {
    usage: Mutex<Option<UsageResponse>>,
    tier: Mutex<String>,
    tray_metric: Mutex<String>, // "weekly", "session", "sonnet"
    notified_thresholds: Mutex<std::collections::HashSet<String>>, // track which alerts fired
}

#[tauri::command]
async fn get_usage(state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let usage = state.usage.lock().unwrap().clone();
    let tier = state.tier.lock().unwrap().clone();
    let tray_metric = state.tray_metric.lock().unwrap().clone();

    Ok(serde_json::json!({
        "usage": usage,
        "tier": tier,
        "trayMetric": tray_metric,
    }))
}

#[tauri::command]
async fn refresh_usage(state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let creds = Credentials::load()?;
    let tier = creds.tier_display();
    let usage = api::fetch_usage(&creds.claude_ai_oauth.access_token).await?;
    let tray_metric = state.tray_metric.lock().unwrap().clone();

    *state.usage.lock().unwrap() = Some(usage.clone());
    *state.tier.lock().unwrap() = tier.clone();

    Ok(serde_json::json!({
        "usage": usage,
        "tier": tier,
        "trayMetric": tray_metric,
    }))
}

#[tauri::command]
async fn set_tray_metric(
    metric: String,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    *state.tray_metric.lock().unwrap() = metric;
    let usage = state.usage.lock().unwrap().clone();
    update_tray(&app, &usage, &state);
    Ok(())
}

fn get_metric_pct(usage: &Option<UsageResponse>, metric: &str) -> f64 {
    let u = match usage.as_ref() {
        Some(u) => u,
        None => return 0.0,
    };
    match metric {
        "session" => u.five_hour.as_ref().map(|l| l.utilization).unwrap_or(0.0),
        "sonnet" => u.seven_day_sonnet.as_ref().map(|l| l.utilization).unwrap_or(0.0),
        _ => u.seven_day.as_ref().map(|l| l.utilization).unwrap_or(0.0),
    }
}

fn get_utilizations(usage: &Option<UsageResponse>) -> (f64, f64, f64) {
    let u = match usage.as_ref() {
        Some(u) => u,
        None => return (0.0, 0.0, 0.0),
    };
    let session = u.five_hour.as_ref().map(|l| l.utilization).unwrap_or(0.0);
    let weekly = u.seven_day.as_ref().map(|l| l.utilization).unwrap_or(0.0);
    let sonnet = u.seven_day_sonnet.as_ref().map(|l| l.utilization).unwrap_or(0.0);
    (session, weekly, sonnet)
}

fn color_for_pct(pct: f64) -> (u8, u8, u8) {
    if pct >= 90.0 {
        (255, 50, 80)
    } else if pct >= 75.0 {
        (255, 120, 20)
    } else if pct >= 50.0 {
        (255, 220, 0)
    } else {
        (0, 255, 136)
    }
}

fn create_pct_icon(pct: f64) -> Vec<u8> {
    let size = 16u32;
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let (r, g, b) = color_for_pct(pct);
    let pct_int = pct.round().min(99.0) as u32;

    // Transparent background with subtle dark fill
    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            pixels[idx] = 15;
            pixels[idx + 1] = 15;
            pixels[idx + 2] = 15;
            pixels[idx + 3] = 160;
        }
    }

    // 4x6 bold font, drawn at 1:1 scale to maximize readability
    // Each glyph is 4 pixels wide, 6 pixels tall
    let font_4x6: [[u8; 6]; 10] = [
        [0b0110, 0b1001, 0b1001, 0b1001, 0b1001, 0b0110], // 0
        [0b0010, 0b0110, 0b0010, 0b0010, 0b0010, 0b0111], // 1
        [0b0110, 0b1001, 0b0010, 0b0100, 0b1000, 0b1111], // 2
        [0b1110, 0b0001, 0b0110, 0b0001, 0b0001, 0b1110], // 3
        [0b1010, 0b1010, 0b1010, 0b1111, 0b0010, 0b0010], // 4
        [0b1111, 0b1000, 0b1110, 0b0001, 0b0001, 0b1110], // 5
        [0b0110, 0b1000, 0b1110, 0b1001, 0b1001, 0b0110], // 6
        [0b1111, 0b0001, 0b0010, 0b0010, 0b0100, 0b0100], // 7
        [0b0110, 0b1001, 0b0110, 0b1001, 0b1001, 0b0110], // 8
        [0b0110, 0b1001, 0b1001, 0b0111, 0b0001, 0b0110], // 9
    ];

    let text = format!("{}", pct_int);
    let char_w = 5i32; // 4px glyph + 1px spacing
    let total_w = text.len() as i32 * char_w - 1;
    let start_x = (size as i32 - total_w) / 2;
    let start_y = (size as i32 - 6) / 2; // center 6px tall font

    // Draw with glow effect
    for (ci, ch) in text.chars().enumerate() {
        let digit = match ch {
            '0'..='9' => (ch as u8 - b'0') as usize,
            _ => continue,
        };
        let glyph = &font_4x6[digit];
        let ox = start_x + ci as i32 * char_w;

        for (row, &bits) in glyph.iter().enumerate() {
            for col in 0..4 {
                if bits & (1 << (3 - col)) != 0 {
                    let px = ox + col;
                    let py = start_y + row as i32;

                    // Draw main pixel
                    if px >= 0 && px < size as i32 && py >= 0 && py < size as i32 {
                        let idx = ((py as u32 * size + px as u32) * 4) as usize;
                        pixels[idx] = r;
                        pixels[idx + 1] = g;
                        pixels[idx + 2] = b;
                        pixels[idx + 3] = 255;
                    }

                    // Subtle glow on adjacent pixels
                    for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let gx = px + dx;
                        let gy = py + dy;
                        if gx >= 0 && gx < size as i32 && gy >= 0 && gy < size as i32 {
                            let gidx = ((gy as u32 * size + gx as u32) * 4) as usize;
                            // Only glow on non-text pixels
                            if pixels[gidx + 3] < 255 {
                                pixels[gidx] = (pixels[gidx] as u16 + r as u16 / 4).min(255) as u8;
                                pixels[gidx + 1] = (pixels[gidx + 1] as u16 + g as u16 / 4).min(255) as u8;
                                pixels[gidx + 2] = (pixels[gidx + 2] as u16 + b as u16 / 4).min(255) as u8;
                                pixels[gidx + 3] = 200;
                            }
                        }
                    }
                }
            }
        }
    }

    pixels
}

fn update_tray(app: &tauri::AppHandle, usage: &Option<UsageResponse>, state: &AppState) {
    let metric = state.tray_metric.lock().unwrap().clone();
    let pct = get_metric_pct(usage, &metric);
    let (session, weekly, sonnet) = get_utilizations(usage);

    let icon_pixels = create_pct_icon(pct);
    let icon = Image::new_owned(icon_pixels, 16, 16);

    if let Some(tray) = app.tray_by_id("pulse-tray") {
        let _ = tray.set_icon(Some(icon));
        let _ = tray.set_tooltip(Some(&format!(
            "Session (5h): {}%\nWeekly: {}% / Sonnet: {}%",
            session.round() as u32,
            weekly.round() as u32,
            sonnet.round() as u32,
        )));
    }
}

fn check_thresholds(app: &tauri::AppHandle, usage: &Option<UsageResponse>, state: &AppState) {
    let thresholds = [50, 75, 90];
    let metrics = [
        ("session", "Session (5h)"),
        ("weekly", "Weekly"),
        ("sonnet", "Sonnet"),
    ];

    let mut notified = state.notified_thresholds.lock().unwrap();

    for (metric_id, metric_name) in &metrics {
        let pct = get_metric_pct(usage, metric_id);
        for &threshold in &thresholds {
            let key = format!("{}-{}", metric_id, threshold);
            if pct >= threshold as f64 && !notified.contains(&key) {
                notified.insert(key);
                let level = match threshold {
                    90 => "CRITICAL",
                    75 => "HIGH",
                    _ => "WARNING",
                };
                let _ = app.notification()
                    .builder()
                    .title(&format!("Burnrate: {} {}%", metric_name, pct.round() as u32))
                    .body(&format!("{}: {} usage at {}%", level, metric_name, pct.round() as u32))
                    .show();
            }
        }
        // Reset notifications when usage drops (after reset)
        if pct < 50.0 {
            for &threshold in &thresholds {
                notified.remove(&format!("{}-{}", metric_id, threshold));
            }
        }
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .plugin(tauri_plugin_notification::init())
        .manage(AppState {
            usage: Mutex::new(None),
            tier: Mutex::new("...".to_string()),
            tray_metric: Mutex::new("weekly".to_string()),
            notified_thresholds: Mutex::new(std::collections::HashSet::new()),
        })
        .invoke_handler(tauri::generate_handler![get_usage, refresh_usage, set_tray_metric])
        .setup(|app| {
            // Check current autostart state
            let autostart_mgr = app.autolaunch();
            let is_autostart = autostart_mgr.is_enabled().unwrap_or(false);

            let autostart_item = CheckMenuItem::with_id(
                app,
                "autostart",
                "Start with Windows",
                true,
                is_autostart,
                None::<&str>,
            )?;
            let quit = MenuItem::with_id(app, "quit", "Quit Burnrate", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&autostart_item, &quit])?;

            let icon_pixels = create_pct_icon(0.0);
            let icon = Image::new_owned(icon_pixels, 16, 16);

            let _tray = TrayIconBuilder::with_id("pulse-tray")
                .icon(icon)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("Auralis Burnrate - loading...")
                .on_menu_event(|app, event| {
                    if event.id == "quit" {
                        app.exit(0);
                    } else if event.id == "autostart" {
                        let mgr = app.autolaunch();
                        let currently_enabled = mgr.is_enabled().unwrap_or(false);
                        if currently_enabled {
                            let _ = mgr.disable();
                        } else {
                            let _ = mgr.enable();
                        }
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();

                        if let Some(window) = app.get_webview_window("pulse") {
                            if window.is_visible().unwrap_or(false) {
                                let _ = window.hide();
                            } else {
                                if let Ok(Some(monitor)) = window.primary_monitor() {
                                    let screen = monitor.size();
                                    let scale = monitor.scale_factor();
                                    let w = 320.0;
                                    let h = 410.0;
                                    let x = (screen.width as f64 / scale) - w - 12.0;
                                    let y = (screen.height as f64 / scale) - h - 52.0;
                                    let _ = window.set_position(tauri::Position::Logical(
                                        tauri::LogicalPosition::new(x, y),
                                    ));
                                }
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        } else {
                            let (x, y) = {
                                let primary = app.primary_monitor().ok().flatten();
                                match primary {
                                    Some(monitor) => {
                                        let screen = monitor.size();
                                        let scale = monitor.scale_factor();
                                        let w = 320.0;
                                        let h = 410.0;
                                        (
                                            (screen.width as f64 / scale) - w - 12.0,
                                            (screen.height as f64 / scale) - h - 52.0,
                                        )
                                    }
                                    None => (800.0, 400.0),
                                }
                            };

                            let _window = WebviewWindowBuilder::new(
                                app,
                                "pulse",
                                WebviewUrl::App("index.html".into()),
                            )
                            .title("Auralis Burnrate")
                            .inner_size(320.0, 410.0)
                            .position(x, y)
                            .resizable(false)
                            .decorations(false)
                            .always_on_top(true)
                            .skip_taskbar(true)
                            .build()
                            .expect("Failed to create window");
                        }
                    }
                })
                .build(app)?;

            // Initial fetch
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(creds) = Credentials::load() {
                    let tier = creds.tier_display();
                    if let Ok(usage) = api::fetch_usage(&creds.claude_ai_oauth.access_token).await {
                        let state = app_handle.state::<AppState>();
                        let usage_ref = Some(usage.clone());
                        *state.usage.lock().unwrap() = Some(usage);
                        *state.tier.lock().unwrap() = tier;
                        update_tray(&app_handle, &usage_ref, &state);
                        check_thresholds(&app_handle, &usage_ref, &state);
                    }
                }
            });

            // Auto-refresh every 5 minutes
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(tokio::time::Duration::from_secs(300)).await;
                    if let Ok(creds) = Credentials::load() {
                        let tier = creds.tier_display();
                        if let Ok(usage) =
                            api::fetch_usage(&creds.claude_ai_oauth.access_token).await
                        {
                            let state = app_handle.state::<AppState>();
                            let usage_ref = Some(usage.clone());
                            *state.usage.lock().unwrap() = Some(usage);
                            *state.tier.lock().unwrap() = tier;
                            update_tray(&app_handle, &usage_ref, &state);
                            check_thresholds(&app_handle, &usage_ref, &state);

                            if let Some(window) = app_handle.get_webview_window("pulse") {
                                let _ = window.emit("usage-updated", ());
                            }
                        }
                    }
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error building app")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested { api, code, .. } => {
                // Only prevent exit when triggered by window close (code None),
                // allow explicit exit (from Quit menu, code Some)
                if code.is_none() {
                    api.prevent_exit();
                }
            }
            tauri::RunEvent::WindowEvent {
                event: tauri::WindowEvent::CloseRequested { api, .. },
                label,
                ..
            } => {
                // Hide window instead of closing
                api.prevent_close();
                if let Some(window) = app.get_webview_window(&label) {
                    let _ = window.hide();
                }
            }
            _ => {}
        });
}
