//! 托盘图标 + 右键菜单。
//!
//! Windows 上必须在运行事件循环的线程创建，因此由 `GuiApp::create`
//! （eframe 的 app creator，主线程）调用。

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::{icons, UiMsg};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayAction {
    Show,
    PauseResume,
    Stop,
    Accept,
    Decline,
    OpenPending,
    Quit,
}

/// 托盘展示所需的状态快照。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TrayState {
    pub kind: TrayKind,
    pub pending: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayKind {
    Idle,
    Running,
    Paused,
    Awaiting,
}

pub struct Tray {
    icon: TrayIcon,
    last: Mutex<Option<TrayState>>,
}

impl Tray {
    pub fn new(tx: Sender<UiMsg>, ctx: eframe::egui::Context) -> Option<Self> {
        let tx = Arc::new(Mutex::new(tx));

        {
            let tx = tx.clone();
            let ctx = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |ev| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = ev
                {
                    send(&tx, TrayAction::Show);
                    ctx.request_repaint();
                }
            }));
        }
        {
            let tx = tx.clone();
            let ctx = ctx.clone();
            MenuEvent::set_event_handler(Some(Arc::new(move |ev: MenuEvent| {
                if let Some(action) = action_from_id(ev.id.as_ref()) {
                    send(&tx, action);
                    ctx.request_repaint();
                }
            })));
        }

        let icon = Icon::from_rgba(icons::clock_icon(0), icons::ICON_SIZE, icons::ICON_SIZE).ok()?;
        let tray = TrayIconBuilder::new()
            .with_id("timetracker")
            .with_tooltip("时间统计")
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        Some(Self {
            icon: tray,
            last: Mutex::new(None),
        })
    }

    /// 状态变化时刷新图标角标、提示文字与菜单。
    pub fn update(&self, st: TrayState, tooltip: &str) {
        let mut last = self.last.lock().unwrap();
        if *last == Some(st) {
            return;
        }
        *last = Some(st);

        if let Ok(icon) = Icon::from_rgba(icons::clock_icon(st.pending), icons::ICON_SIZE, icons::ICON_SIZE)
        {
            let _ = self.icon.set_icon(Some(icon));
        }
        let _ = self.icon.set_tooltip(Some(tooltip));
        if let Some(menu) = build_menu(&st) {
            self.icon.set_menu(Some(Box::new(menu)));
        }
    }
}

fn send(tx: &Arc<Mutex<Sender<UiMsg>>>, action: TrayAction) {
    if let Ok(tx) = tx.lock() {
        let _ = tx.send(UiMsg::Tray(action));
    }
}

fn action_from_id(id: &str) -> Option<TrayAction> {
    Some(match id {
        "show" => TrayAction::Show,
        "pause_resume" => TrayAction::PauseResume,
        "stop" => TrayAction::Stop,
        "accept" => TrayAction::Accept,
        "decline" => TrayAction::Decline,
        "pending" => TrayAction::OpenPending,
        "quit" => TrayAction::Quit,
        _ => return None,
    })
}

fn build_menu(st: &TrayState) -> Option<Menu> {
    let menu = Menu::new();
    let append = |item: &dyn tray_icon::menu::IsMenuItem| -> Option<()> {
        menu.append(item).ok()
    };

    append(&MenuItem::with_id("show", "显示主窗口", true, None))?;
    append(&PredefinedMenuItem::separator())?;
    match st.kind {
        TrayKind::Idle => {}
        TrayKind::Running => {
            append(&MenuItem::with_id("pause_resume", "暂停", true, None))?;
            append(&MenuItem::with_id("stop", "停止计时", true, None))?;
        }
        TrayKind::Paused => {
            append(&MenuItem::with_id("pause_resume", "继续", true, None))?;
            append(&MenuItem::with_id("stop", "停止计时", true, None))?;
        }
        TrayKind::Awaiting => {
            append(&MenuItem::with_id("accept", "继续（计入统计）", true, None))?;
            append(&MenuItem::with_id("decline", "停止（不计入）", true, None))?;
        }
    }
    append(&PredefinedMenuItem::separator())?;
    let pending_text = if st.pending > 0 {
        format!("待确认 {} 条（点击查看）", st.pending)
    } else {
        "没有待确认记录".to_string()
    };
    append(&MenuItem::with_id("pending", pending_text, st.pending > 0, None))?;
    append(&PredefinedMenuItem::separator())?;
    append(&MenuItem::with_id("quit", "退出", true, None))?;
    Some(menu)
}
