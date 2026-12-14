use std::sync::atomic::{AtomicU8, Ordering};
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

/// 关窗流程的状态（迁移规则见 `on_window_event`）。
pub const GATE_IDLE: u8 = 0;
/// 握手进行中：期间的连点只拦窗口，不再并发发第二次 `flush-request`
pub const GATE_IN_FLIGHT: u8 = 1;
/// 握手失败过一次：再点一次会**重试**保存
pub const GATE_FAILED: u8 = 2;
/// 已经失败两次：再点一次放行关闭（用户明确放弃未保存的内容）
pub const GATE_FORCE: u8 = 3;

/// 关窗前的保存状态机。
///
/// 修复前只有「第一次握手、第二次直接放行」两态：保存失败后第二次点 × 会丢掉最后一段输入，
/// 而当时的提示写的是「可强制关闭」，没有说会丢字。现在第二次点击先重试保存，
/// 仍然失败才在第三次点击放行，每一步的提示都写明未保存修改的下落。
#[derive(Clone, Default)]
pub struct ClosingGate(pub Arc<AtomicU8>);

/// 关闭窗口前等待前端落盘的最长时间。
///
/// 一次保存要把整个花匣重新打包成 tar 并 fsync，花匣越大越慢；原来的 500ms
/// 对几十 MB 的花匣或 U 盘/网络盘不够，超时会打断写入并丢掉最后一段输入。
const CLOSE_FLUSH_TIMEOUT: Duration = Duration::from_millis(3000);

/// 导航守卫插件：只放行应用自身的页面与 IPC 通道，其余导航一律拒绝。
///
/// 白名单按平台取：
/// - Linux / macOS：应用页面是 `tauri://localhost`，IPC 走 `ipc:` 自定义协议；
/// - Windows：应用页面是 `http(s)://tauri.localhost`，IPC 走 `http://ipc.localhost`；
/// - 开发模式（`cfg!(dev)`）额外放行 `localhost`，即 `devUrl`。
fn nav_guard<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::<R, ()>::new("nav-guard")
        .on_navigation(|_webview, url| {
            let host = url.host_str().unwrap_or_default();
            match url.scheme() {
                "tauri" | "ipc" => true,
                "http" | "https" => {
                    matches!(host, "tauri.localhost" | "ipc.localhost")
                        || (cfg!(dev) && host == "localhost")
                }
                _ => false,
            }
        })
        .build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 非 UTF-8 的文件名（Linux 上的 Latin-1 文件名）会让 `std::env::args()` 直接 panic，
    // 表现为「双击没反应」。改用 args_os + lossy 转换：路径对不上时由 open_box 报「文件不存在」，
    // 而不是整个应用起不来。
    let mut arg_notice: Option<String> = None;
    let mut startup_hx: Option<String> = None;
    for arg in std::env::args_os().skip(1) {
        let s = arg.to_string_lossy();
        if s.contains('\u{FFFD}') && arg_notice.is_none() {
            // 状态栏提示区放不下长句，控制在 20 个字以内
            arg_notice = Some("文件名含无法识别的字符，请手动打开该花匣".to_string());
        }
        if startup_hx.is_none() && s.to_lowercase().ends_with(".hxl") {
            startup_hx = Some(s.into_owned());
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // 导航守卫：只放行应用自身的页面与 IPC 通道。
        //
        // 快照预览里的外链一旦被点到，整页会被导航到外站：编辑器随页面卸载，未保存内容一起消失，
        // 而且全仓库此前没有任何导航拦截。前端已把预览里的链接改成纯文本，这里是第二道防线。
        .plugin(nav_guard())
        .setup(move |app| {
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

            let (settings, settings_notice) =
                settings::load_with_notice(&paths::note_settings_path(&root));
            let state = AppState { settings };
            app.manage(Mutex::new(state));
            // 启动提示必须让用户看见：迁移、设置解析失败、启动参数异常都属于「静默就出事」的情况
            let mut notices: Vec<String> = Vec::new();
            if let Some(n) = fallback_notice {
                notices.push(n);
            }
            if let Some(n) = migrate_notice {
                notices.push(n);
            }
            if let Some(n) = settings_notice {
                notices.push(n);
            }
            if let Some(n) = arg_notice {
                notices.push(n);
            }
            app.manage(Mutex::new(StartupNotice(if notices.is_empty() {
                None
            } else {
                Some(notices.join("；"))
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
            // 关窗握手：第一次点 × 先请前端落盘，确认成功才销毁窗口。
            // 所有状态迁移都发生在主线程（事件回调与 run_on_main_thread 回调），无需 CAS。
            let gate = window.state::<ClosingGate>().inner().0.clone();
            let prev = gate.load(Ordering::SeqCst);
            if prev == GATE_FORCE {
                // 已经失败两次：用户明确选择放弃未保存的内容，放行
                return;
            }
            api.prevent_close();
            if prev == GATE_IN_FLIGHT {
                // 上一次握手还没结束：连点只拦窗口，不能并发再发一次 flush-request
                // （修复前连点会在 flush 中途直接销毁窗口）
                return;
            }
            gate.store(GATE_IN_FLIGHT, Ordering::SeqCst);
            // 第一次点击是首次尝试，失败后的点击是重试
            let attempt = if prev == GATE_IDLE { 1 } else { 2 };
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
                        // 第一次失败后允许重试；第二次失败才让下一次点击放行
                        let next = if attempt == 1 { GATE_FAILED } else { GATE_FORCE };
                        gate.store(next, Ordering::SeqCst);
                        let reason = if timed_out { "保存超时" } else { "保存失败" };
                        // 提示必须写明未保存修改的下落：修复前只说「可强制关闭」，没提会丢字
                        let msg = if next == GATE_FAILED {
                            format!(
                                "{reason}，窗口未关闭；未保存的修改仍在编辑器里，再点一次 × 会重试保存"
                            )
                        } else {
                            format!(
                                "{reason}，窗口未关闭；再点一次 × 将丢弃未保存的修改并关闭窗口"
                            )
                        };
                        let _ = win.emit("close-blocked", msg);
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
