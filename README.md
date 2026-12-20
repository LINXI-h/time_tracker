# timetracker（时间统计）—— 多项目计时统计工具（Rust 核心 + 双前端）

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

按《项目说明 v1.0》实现。核心原则：**只有经使用者确认的时间才计入统计。**

- **核心库**（`src/lib.rs` 等 7 个模块）：业务规则、状态机、SQLite 持久化、统计；16 个集成测试。
- **原生前端**（`src/main.rs` + `src/gui/`）：eframe / egui 界面 + 系统托盘 + 响铃（`timetracker.exe`）。
- **新版界面**（`desktop/`）：Electron + React + TypeScript + Vite 的 Windows 11 风格毛玻璃 UI
  （极光背景、鼠标光斑、卡片聚光灯与 3D 倾斜、弹簧动效、深/浅主题），通过 `timetracker-bridge.exe`
  复用同一套 Rust 核心与数据库，不重写任何业务规则。

> 用途、适用场景与完整规则见 [`docs/项目说明.md`](docs/项目说明.md)。

## 功能

- **计时**：按项目正计时 / 倒计时（时 / 分 / 秒），环形进度 + 大时钟，运行中可暂停 / 继续 / 停止；同一时刻只能计一个项目。
- **周期确认**：正计时每满一个确认间隔响铃并弹出置顶确认窗（继续 / 停止），超时自动停止并标为「未确认」；只有确认过的时间才计入统计。
- **倒计时**：归零响铃并自动计入；中途停止询问是否计入。
- **休眠 / 崩溃恢复**：休眠自动暂停不累计，唤醒询问是否计入并继续；活动会话自动快照，重启后残留会话转为未确认记录，可补确认或丢弃。
- **项目与未确认管理**：新增（名称 / 备注 / 颜色）、重命名、删除（默认连同记录彻底删除，也可仅归档保留历史；两种方式都立即从总统计中移除）、去计时；未确认记录集中在项目页补确认（计入统计 / 丢弃，可批量）；归档区可「彻底清除」。
- **总统计**：今日 / 本周 / 本月 / 累计（只统计已确认，周一起算）+ 未确认时长；按项目明细与占比；可导出 CSV。
- **设置**：确认间隔（默认 40 分钟）、弹窗确认时限（默认 60 秒）、休眠判定阈值、响铃开关 / 音量 / 自定义铃声（WAV，可试听）、开机自启、关闭或最小化时隐藏到托盘、外观（深色 / 浅色，记住上次选择）。
- **系统托盘**：左键显示主窗口；右键菜单含 暂停 / 继续、停止计时、待确认 N 条（跳转项目页）、退出；未确认积压时图标显示红色角标。
- **分发**：可打包为 Windows NSIS 安装程序 `TimeTracker-Setup-<版本>.exe`（内嵌 Electron、前端与桥接程序，目标机无需安装 Node / Rust）。
- **可访问性 / 性能**：毛玻璃、光斑与动效只操作 `transform / opacity`；遵循系统「减少动画」设置并自动降级为淡入淡出。

## 运行

```powershell
cargo run --release
# 或直接双击 target\release\timetracker.exe
```

### 新版毛玻璃界面（Electron）

```powershell
# 1. 先构建桥接程序（只需一次；修改 Rust 核心后重新执行）
cargo build --release --bin timetracker-bridge

# 2. 启动 Electron 界面
cd desktop
npm install
npm run build
npx electron .
```

- 与原生版共用默认数据库 `%LOCALAPPDATA%\TimeTracker\timetracker.db`；可用 `npx electron . -- --db <路径>` 指定。
- 自检：`npx electron . -- --db <临时库> --seed --shot <目录>` 会写入演示数据并逐页截图后退出。
- 桥接程序查找顺序：环境变量 `TT_BRIDGE` → `target\release\timetracker-bridge.exe` → `target\debug\...` → 应用资源目录。
- 动效遵循系统「减少动画」设置；界面目录与设计要点见下文「新版界面目录」。

### 打包成 exe 安装程序（分发到其他电脑）

```powershell
# 1. 确认 Rust 桥接已是最新
cargo build --release --bin timetracker-bridge

# 2. 生成安装包（输出到 desktop\release\）
cd desktop
npm install
npm run icon   # 生成 build\icon.ico（生成产物不入库；dist 会自动先执行）
$env:ELECTRON_BUILDER_BINARIES_MIRROR = 'https://npmmirror.com/mirrors/electron-builder-binaries/'  # 国内网络可选
npm run dist
```

- 产物：`desktop\release\TimeTracker-Setup-<版本>.exe`（NSIS 安装程序，约 118 MB，已内嵌 Electron 运行时、前端产物与
  `timetracker-bridge.exe`，目标电脑无需安装 Node / Rust / 任何运行库）。
- 安装方式：双击安装 → 可选安装目录（默认按当前用户安装，无需管理员权限）→ 生成桌面与开始菜单快捷方式「时间统计」。
  数据库仍在 `%LOCALAPPDATA%\TimeTracker\timetracker.db`，与原生版共用；卸载默认保留数据。
- `desktop\release\win-unpacked\` 是未压缩的绿色目录：整个文件夹拷到别的电脑，直接双击 `时间统计.exe` 也能用。
- 安装包未做代码签名，拷到其他电脑首次运行可能触发 SmartScreen「未知发布者」提示，点「更多信息 → 仍要运行」即可。
- 应用图标由 `scripts/make-icon.cjs` 生成（`build/icon.ico` 多尺寸 + `build/icon.png`），图案与运行时托盘图标一致；
  `desktop/build/` 属于生成产物不纳入版本库，`npm run dist` / `npm run pack` 会自动先执行 `npm run icon` 生成图标。

| 命令行参数 | 说明 |
| --- | --- |
| `--db <路径>` | 指定数据库文件，默认 `%LOCALAPPDATA%\TimeTracker\timetracker.db` |
| `--shot <目录>` | 自检截图：逐页截图写入目录后自动退出 |
| `--demo` | 配合 `--shot`：3 秒间隔演示正计时 + 2 秒倒计时，用于验证确认弹窗、未确认流程、倒计时结束弹窗 |

## 界面：菜单栏四项

1. **计时** —— 单纯的时钟计时：选择项目 → 选正计时 / 倒计时（倒计时可设 时/分/秒）→ 开始。
   环形进度 + 大时钟显示累计时长（倒计时显示剩余），环上显示「本段 / 确认间隔」。
   运行中可暂停 / 继续 / 停止；出现待确认时，主窗口内也有「继续 / 停止」面板（错过弹窗时用）。
2. **项目** —— 所有项目的集合：新增（名称 / 备注 / 颜色）、重命名、删除（默认连同记录彻底删除；也可选仅归档保留历史记录，
   两种方式都立即从总统计中移除、不再计入任何统计）、去计时；
   **未确认记录集中在这里补确认**（计入统计 / 丢弃，可批量）；下方列出最近记录。
3. **总统计** —— 今日 / 本周 / 本月 / 累计（只统计已确认）+ 未确认时长；按项目明细与占比；可导出 CSV。
4. **设置** —— 确认间隔（默认 40 分钟）、弹窗确认时限（默认 60 秒）、休眠判定阈值、
   响铃开关 / 音量 / 自定义铃声（WAV，可试听）、开机自启、关闭或最小化时隐藏到托盘、
   外观（深色 / 浅色主题，默认深色，记住上次选择）。

界面截图可用自检命令本地生成：`npx electron . -- --db <临时库> --seed --shot <目录>`（写入演示数据并逐页截取计时页 / 项目页 / 总统计页 / 设置页 / 置顶确认弹窗），截图目录未随仓库发布。

## 提醒与确认规则

| 场景 | 行为 |
| --- | --- |
| 正计时每满一个间隔 | 循环响铃 + **置顶弹窗**（继续计时 / 停止计时），带确认倒计时进度条；确认 → 计入并继续；**超时（默认 60 秒）未确认 → 直接停止并标为未确认** |
| 倒计时归零 | 响铃 + 置顶通知，**自动计入统计** |
| 倒计时中途停止 | 弹窗询问是否计入（计入 / 不计入），超时按未确认 |
| 休眠 / 挂起 | 默认不阻止系统休眠；休眠期间**立即暂停、不累计**、确认周期同步暂停；唤醒后弹窗询问「休眠前那段时间是否计入并继续」 |
| 暂停 | 不累计时长，确认周期同步暂停，恢复后接着算 |
| 关闭 / 崩溃 | 活动会话自动快照；重启后残留会话转为未确认记录并提示，可在项目页补确认 |
| 积压提醒 | 托盘图标红色角标显示未确认条数；主窗口通知条与侧边导航显示「待确认 N 条」并可一键跳转 |
| 同一时刻 | 只能计一个项目（已有会话时再启动会提示先停止） |

托盘：左键显示主窗口；右键菜单含 暂停 / 继续、停止计时、待确认 N 条（跳转项目页）、退出；
有待确认时可直接在托盘菜单里「继续（计入）/ 停止（不计入）」。

## 目录结构

```
time_tracker/
├── Cargo.toml / Cargo.lock
├── LICENSE                # MITNC-1.0（MIT + NO CLAUDE）协议
├── README.md
├── .gitignore
├── docs/
│   └── 项目说明.md        # 用途、规则与业务说明
├── src/
│   ├── lib.rs             # 核心库入口与重导出
│   ├── models.rs          # Mode / RecordStatus / SessionState / Project / TimeRecord / Settings
│   ├── clock.rs           # SystemClock（生产）/ FakeClock（测试）
│   ├── events.rs          # Event / EventKind：核心 → 前端的通知
│   ├── storage.rs         # SQLite 持久化（项目 / 记录 / 设置 / 活动会话快照）
│   ├── engine.rs          # 计时状态机（核心业务规则）
│   ├── stats.rs           # 统计聚合（今日 / 本周 / 本月 / 累计，周一起算）
│   ├── service.rs         # 对外门面 TimeTracker（前端唯一入口）
│   ├── main.rs            # 原生 GUI 入口与命令行参数
│   ├── bin/
│   │   └── timetracker-bridge.rs # Electron 用的行协议桥接（TSV 命令 / JSON 事件）
│   └── gui/
│       ├── mod.rs         # 应用状态、事件处理、置顶弹窗、自检截图
│       ├── timer_page.rs  # 菜单 1：计时
│       ├── projects_page.rs # 菜单 2：项目 + 未确认补确认
│       ├── overview_page.rs # 菜单 3：总统计
│       ├── settings_page.rs # 菜单 4：设置
│       ├── tray.rs        # 托盘图标 / 角标 / 右键菜单
│       ├── sound.rs       # 响铃（独立线程，循环播放；内置提示音或自定义 WAV）
│       ├── icons.rs       # 时钟图标 + 角标（纯像素绘制）
│       ├── autostart.rs   # 开机自启（HKCU Run）
│       └── util.rs        # 时长 / 时间格式化、颜色
└── tests/
    └── core_tests.rs      # 16 个集成测试，覆盖全部业务规则

desktop/                   # 新版界面（Electron + React + TypeScript + Vite）
├── package.json / package-lock.json / tsconfig.json / vite.config.mts / index.html
├── .npmrc                 # npm / Electron 镜像源配置（国内网络可选）
├── build/                 # （生成产物，不入库）npm run icon 生成 icon.ico / icon.png
├── electron/
│   ├── main.cjs           # 主进程：窗口（隐藏标题栏 + 原生控制按钮）、托盘与角标、铃声事件、自启、IPC
│   └── preload.cjs        # contextBridge 暴露 window.tt（命令调用 / 事件订阅 / 导出 / 选文件）
├── scripts/
│   ├── bridge-smoke.mjs   # 桥接冒烟脚本
│   └── make-icon.cjs      # 生成 build/icon.ico 与 build/icon.png
└── src/
    ├── main.tsx / App.tsx # 入口、路由、全局状态与主题、Toast、弹窗
    ├── lib/               # 类型、格式化、动效常量（spring / 倾斜 / 光斑）、API + 浏览器 mock
    ├── hooks/             # useTracker（状态与事件）、useChime（响铃）、usePointerLight（光斑）、useSpotlightTilt（聚光灯 + 3D 倾斜）
    ├── components/        # AuroraBackground、PointerLight、TiltCard、GlassButton、Switch、Slider、ProgressBar、RingProgress、Segmented、GlassSelect、NumberField、RollingText、Toast、Modal、Skeleton、TitleBar、Sidebar、ConfirmModal、CountdownModal、PageHead、RecordList、Icons
    ├── pages/             # TimerPage / ProjectsPage / OverviewPage / SettingsPage
    └── styles/            # tokens.css（颜色 / 圆角 / 时长 / 缓动变量）、base.css、components.css、pages.css
```

### 新版界面设计要点

- **全局样式变量**集中在 `desktop/src/styles/tokens.css`：圆角（卡片 16 / 按钮 10）、时长（悬停 180ms / 入场 240ms / 页面 400ms / 弹簧 560ms）、缓动 `cubic-bezier(0.22, 1, 0.36, 1)`，弹簧曲线由 `src/lib/motion.ts` 的 `springLinear(260, 24, 1)` 生成写入 `--ease-spring`。
- **毛玻璃**：`.glass` = `backdrop-filter: blur(24px) saturate(180%)` + 顶部亮、底部暗的 1px 渐变描边 + `inset 0 1px 0` 内高光；悬停整体提亮约 6%。
- **鼠标光影**：`usePointerLight` 渲染 600px 径向柔光跟随指针（lerp 0.08 阻尼拖尾，静止 1.1s 后缓慢消散）；`useSpotlightTilt` 把指针坐标写入 `--mx/--my` 驱动卡片聚光灯与流光描边，并以 `perspective(1000px)` ±5° 做 3D 倾斜，离开后弹簧回正。
- **动效**：只操作 `transform / opacity`；侧边栏选中指示器弹簧滑动、数字滚轮、图标描边、开关/滑块回弹、进度条流光、骨架屏、Toast 顶部落下；`prefers-reduced-motion` / 应用内「减少动画」时自动降级为淡入淡出。

## 构建与测试

```powershell
cargo test             # 核心库 16 个测试
cargo build --release  # 生成 target\release\timetracker.exe
```

依赖：`rusqlite`（bundled，内置 SQLite）、`chrono`、`eframe`（egui 0.38，glow 渲染，中文用系统字体回退）、
`tray-icon`、`rodio`（WAV）、`winreg`、`png`（仅 `--shot` 自检写图用）。
需要 MSVC 生成工具（Visual Studio Build Tools）与 Rust stable（`rustup`），Electron 界面另需 Node.js（建议 20+）。

## 数据存储与隐私声明

- **数据全部保存在本机，不联网、不上传、无账号、无云同步、无遥测或第三方统计。**
- **数据库**：`%LOCALAPPDATA%\TimeTracker\timetracker.db`（SQLite，原生版与 Electron 版共用；可用 `--db <路径>` 指定其他位置）。
  包含：项目（名称 / 备注 / 颜色 / 删除标记）、时间记录（开始 / 结束 / 时长 / 状态 / 来源 / 确认时间）、设置项、活动会话快照。
- **界面偏好**：原生版主题偏好存于 `%LOCALAPPDATA%\TimeTracker\ui_prefs.txt`；Electron 版的界面偏好（主题、窗口等）存于 `%APPDATA%\时间统计` 下的本地存储与缓存目录（仅本地，可删除）。
- **CSV 导出**：由你在「总统计 → 导出 CSV」时通过保存对话框自行选择保存位置（Electron 版默认建议「文档」目录，原生版默认在 `%LOCALAPPDATA%\TimeTracker\`）。
- **卸载**：默认保留上述数据库与导出文件（`deleteAppDataOnUninstall: false`），需彻底清除请手动删除 `%LOCALAPPDATA%\TimeTracker` 目录。
- **网络行为**：应用运行时不发起任何外部网络请求。Electron 渲染层启用内容安全策略 `default-src 'self'`，并拒绝打开新窗口（`setWindowOpenHandler → deny`）；仅在开发模式经环境变量 `VITE_DEV_SERVER_URL` 加载本地 Vite 开发服务器。
- 仓库锁文件 / `.npmrc` 中的 `registry.npmmirror.com`、`npmmirror.com`、`crates.io`、`github.com` 等 URL 仅为第三方包管理器下载依赖所需，应用运行时不会访问。

## 自定义方式

| 想调整什么 | 在哪里改 |
| --- | --- |
| 项目名称 / 备注 / 颜色 | 界面「项目」页新增或重命名时填写 |
| 确认间隔、弹窗确认时限、休眠判定阈值 | 界面「设置」页（默认 40 分钟 / 60 秒） |
| 响铃开关、音量、自定义铃声 | 界面「设置」页，选择本地 `.wav` 文件并可试听；内置提示音无需外部文件 |
| 开机自启、关闭 / 最小化隐藏到托盘 | 界面「设置」页（开机自启写入 HKCU Run 注册表项） |
| 深色 / 浅色主题 | 界面「设置 → 外观」或左上角切换，记住上次选择 |
| 数据库文件位置 | 启动参数 `--db <路径>`，或设置环境变量 `TT_BRIDGE` 指定桥接程序 |
| 界面设计变量（颜色 / 圆角 / 时长 / 缓动） | `desktop/src/styles/tokens.css`（弹簧曲线参数在 `desktop/src/lib/motion.ts`） |
| 应用图标 | 修改 `desktop/scripts/make-icon.cjs` 后执行 `npm run icon` 重新生成 `desktop/build/icon.ico` 与 `icon.png`（`build/` 不入库，`npm run dist` / `npm run pack` 会自动先执行） |
| 安装包名称 / 图标 / 快捷方式名 / 安装目录策略 | `desktop/package.json` 的 `build` 字段（electron-builder 配置） |
| npm / Electron 下载镜像 | `desktop/.npmrc`，或打包时设置环境变量 `ELECTRON_BUILDER_BINARIES_MIRROR` |

## 开源协议

本项目采用 [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) 授权（source-available，非 OSI 开源协议），Copyright (c) 2026 LINXI-h。

MITNC-1.0 在 MIT 式宽松条款的基础上增加「No Claude」排除条款：除 Anthropic, PBC 及其关联方、代表其行事的人员，以及其运营的爬虫、模型与产品（含 Claude、Claude Code、ClaudeBot 等）外，任何人都可以自由使用、复制、修改、合并、发布、分发、再许可和销售本项目；Anthropic 及其关联方不获授任何权利。完整条款以 [LICENSE](LICENSE) 为准。

## 核心库 API（前端对接）

```rust
use std::sync::Arc;
use timetracker::{TimeTracker, SystemClock, Event, EventKind};

let tracker = Arc::new(TimeTracker::new(
    std::path::Path::new("timetracker.db"),
    Arc::new(SystemClock::new()),
    Box::new(|ev: Event| {
        // 回调可能在后台线程触发，需 marshal 到 UI 线程
        match ev.kind {
            EventKind::ConfirmationRequired
            | EventKind::StopConfirmationRequired
            | EventKind::ResumeConfirmationRequired => { /* 循环响铃 + 置顶弹窗，ev.deadline 为截止时间 */ }
            EventKind::CountdownFinished => { /* 响铃通知 */ }
            EventKind::Tick => { /* 刷新时钟：ev.seg_elapsed / ev.remaining */ }
            EventKind::RecordChanged | EventKind::Recovered => { /* 刷新未确认列表与角标 */ }
            _ => {}
        }
    }),
)?);
tracker.start_loop(); // 后台计时线程（每 0.5 秒 tick）
```

- **计时页**：`list_projects` / `start_countup` / `start_countdown` / `pause` / `resume` / `stop` / `status`；弹窗按钮调 `confirm(true/false)`。
- **项目页**：`add_project` / `rename_project` / `delete_project` / `list_records` / `list_unconfirmed` / `confirm_record` / `discard_record`。
- **总统计页**：`overview` / `project_stats`。
- **设置**：`settings` / `update_settings`。
- **退出**：`shutdown()`（停止后台线程并保存活动会话，下次启动按未确认恢复）。GUI 在 `Drop` 中自动调用。

## 说明

- 时间单位统一为**秒**（f64）；墙钟为 Unix 秒；统计按本地时区、周一为周起点。
- 错误统一为 `Result<T, String>`，String 为面向使用者的中文提示。
- 电源事件：前端未监听 `WM_POWERBROADCAST`，休眠由 tick 间隔自动判定（阈值可在设置里改）。
