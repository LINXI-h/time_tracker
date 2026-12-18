//! 时间统计（TimeTracker）—— Rust 原生 GUI 入口。
//!
//! 命令行：
//! - `--db <路径>`：指定数据库文件（默认 `%LOCALAPPDATA%\TimeTracker\timetracker.db`）
//! - `--shot <目录>`：自检截图，逐页截图后自动退出
//! - `--demo`：配合 `--shot`，用 3 秒间隔跑一次演示计时以验证确认弹窗与未确认流程

mod gui;

use std::path::PathBuf;

struct Args {
    db: Option<PathBuf>,
    shot: Option<PathBuf>,
    demo: bool,
    help: bool,
}

fn parse_args() -> Args {
    let mut args = Args {
        db: None,
        shot: None,
        demo: false,
        help: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--db" => args.db = it.next().map(PathBuf::from),
            "--shot" => args.shot = it.next().map(PathBuf::from),
            "--demo" => args.demo = true,
            "-h" | "--help" => args.help = true,
            _ => {}
        }
    }
    args
}

fn default_db_path() -> PathBuf {
    if let Ok(p) = std::env::var("TIMETRACKER_DB") {
        return PathBuf::from(p);
    }
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("TimeTracker").join("timetracker.db")
}

fn main() -> eframe::Result<()> {
    let args = parse_args();
    if args.help {
        println!(
            "时间统计 TimeTracker\n\
             用法：timetracker [--db <路径>] [--shot <目录>] [--demo]\n\
             --db    指定数据库文件（默认 %LOCALAPPDATA%\\TimeTracker\\timetracker.db）\n\
             --shot  自检截图：逐页截图写入目录后自动退出\n\
             --demo  配合 --shot：3 秒间隔演示计时，验证确认弹窗与未确认流程"
        );
        return Ok(());
    }

    let db = args.db.clone().unwrap_or_else(default_db_path);
    if let Some(dir) = db.parent() {
        let _ = std::fs::create_dir_all(dir);
    }

    eframe::run_native(
        "时间统计",
        gui::native_options(),
        Box::new(move |cc| gui::GuiApp::create(cc, db, args.shot, args.demo)),
    )
}
