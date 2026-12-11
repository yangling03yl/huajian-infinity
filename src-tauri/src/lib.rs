use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{Emitter, Manager, WindowEvent};

mod box_store;
mod commands;
mod models;
mod note_doc;
mod paths;
mod settings;

use box_store::BoxStore;
use commands::StartupNotice;
use settings::AppState;

/// 关窗握手的三态：前端尚未应答 / 已落盘 / 落盘失败。
/// 用 `Arc` 是为了能移进等待线程。
pub const ACK_PENDING: u8 = 0;
pub const ACK_OK: u8 = 1;
pub const ACK_FAILED: u8 = 2;

/// 关窗握手结果，由 `flush_ack` 写入。
#[derive(Clone, Default)]
pub struct FlushAck(pub Arc<AtomicU8>);

/// 已经进入「关窗前的保存」流程：连点 × 时不重复触发，直接放行
#[derive(Clone, Default)]
pub struct ClosingGate(pub Arc<AtomicBool>);

/// 关闭窗口前等待前端落盘的最长时间。
///
/// 一次保存要把整个花匣重新打包成 tar 并 fsync，花匣越大越慢；原来的 500ms
/// 对几十 MB 的花匣或 U 盘/网络盘不够，超时会打断写入并丢掉最后一段输入。
const CLOSE_FLUSH_TIMEOUT: Duration = Duration::from_millis(3000);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let startup_hx = std::env::args()
        .skip(1)
        .find(|a| a.to_lowercase().ends_with(".hxl"));

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // 用户数据根目录与 app 标识符无关：<config_dir>/huajian
            let mut fallback_notice: Option<String> = None;
            let config_dir = match app.path().config_dir() {
                Ok(d) => d,
                Err(e) => {
                    // 回落到临时目录意味着设置与「已打开的花匣列表」重启后就没了，
                    // 静默回落等于静默丢数据，必须让用户看见
                    let tmp = std::env::temp_dir();
                    fallback_notice = Some(format!(
                        "无法取得系统配置目录（{e}），用户数据暂存到 {}，重启后可能丢失",
                        tmp.display()
                    ));
                    tmp
                }
            };
            let root = paths::data_root(&config_dir);

            // 旧版数据一次性导入（幂等；出错不改名旧文件，下次启动重试）
            let migrate_notice = paths::migrate_legacy(&root, &config_dir);

            let state = AppState {
                settings: settings::load(&paths::note_settings_path(&root)),
            };
            app.manage(Mutex::new(state));
            app.manage(Mutex::new(StartupNotice(match (
                fallback_notice,
                migrate_notice,
            ) {
                (Some(a), Some(b)) => Some(format!("{a}；{b}")),
                (a, b) => a.or(b),
            })));
            Ok(())
        })
        .plugin(
            tauri_plugin_single_instance::init(|app, argv, _cwd| {
                if let Some(path) = argv.iter().find(|a| a.to_lowercase().ends_with(".hxl")) {
                    let _ = app.emit("open-hx", path.clone());
                }
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.set_focus();
                    let _ = w.unminimize();
                }
            }),
        )
        .manage(Mutex::new(BoxStore::new()))
        .manage(Mutex::new(startup_hx))
        .manage(FlushAck::default())
        .manage(ClosingGate::default())
        .on_window_event(|window, event| {
            let WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            // 第一次点 × 走握手；握手失败后 gate 保持 true，用户再点一次 × 直接强制关闭
            // （逃生口：保存真的写不进去时，窗口不能永远关不掉）
            let gate = window.state::<ClosingGate>().inner().0.clone();
            if gate.swap(true, Ordering::SeqCst) {
                return;
            }
            // 自动保存是 1.2s 去抖，直接关窗会丢掉最后一次输入：
            // 先请前端 flush，只有确认落盘成功才销毁窗口
            api.prevent_close();
            let acked = window.state::<FlushAck>().inner().0.clone();
            acked.store(ACK_PENDING, Ordering::SeqCst);
            let _ = window.emit("flush-request", ());
            let app = window.app_handle().clone();
            let win = window.clone();
            std::thread::spawn(move || {
                let deadline = Instant::now() + CLOSE_FLUSH_TIMEOUT;
                // 默认按失败处理：超时也不能在没落盘的情况下销毁窗口
                let mut result = ACK_FAILED;
                let mut timed_out = true;
                while Instant::now() < deadline {
                    match acked.load(Ordering::SeqCst) {
                        ACK_PENDING => {}
                        other => {
                            result = other;
                            timed_out = false;
                            break;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                let _ = app.run_on_main_thread(move || {
                    if result == ACK_OK {
                        let _ = win.destroy();
                    } else {
                        let reason = if timed_out { "保存超时" } else { "保存失败" };
                        let _ = win.emit("close-blocked", reason);
                    }
                });
            });
        })
        .invoke_handler(tauri::generate_handler![
            commands::open_box,
            commands::create_box,
            commands::rename_box,
            commands::close_box,
            commands::list_notes,
            commands::read_note,
            commands::write_note,
            commands::create_note,
            commands::rename_note,
            commands::delete_note,
            commands::set_note_color,
            commands::reorder_notes,
            commands::save_box,
            commands::create_snapshot,
            commands::list_snapshots,
            commands::read_snapshot,
            commands::apply_snapshot,
            commands::delete_snapshot,
            commands::write_bytes,
            commands::get_settings,
            commands::set_appearance,
            commands::set_word_count_rule,
            commands::reorder_boxes,
            commands::get_startup_hx,
            commands::get_startup_notice,
            commands::drop_box_path,
            commands::flush_ack,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app, _event| {
            // macOS 的文件关联不走命令行参数，而是通过 RunEvent::Opened 送达
            // （Linux/Windows 走 argv，见上面的 startup_hx 与单实例回调）。
            // 冷启动时前端可能还没挂上 open-hx 监听，所以同时写进启动槽位：
            // 两条路都投递，前端按路径去重，重复投递是空操作。
            #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
            if let tauri::RunEvent::Opened { urls } = _event {
                for url in urls {
                    let Ok(path) = url.to_file_path() else { continue };
                    let Some(p) = path.to_str() else { continue };
                    if !p.to_lowercase().ends_with(".hxl") {
                        continue;
                    }
                    let state = _app.state::<Mutex<Option<String>>>();
                    if let Ok(mut slot) = state.lock() {
                        *slot = Some(p.to_string());
                    }
                    let _ = _app.emit("open-hx", p.to_string());
                }
            }
        })
}
