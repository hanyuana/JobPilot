<div align="center">

# BossHelper · 原生 Rust 跨平台 AI 求职助手

**3 MB 极速单文件桌面端 · 10 大求职平台并发保活 · 智能防误投 · 高德通勤筛选 · AI 简历优化 & 定制 A4 PDF**

![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?logo=windows)
![WebView2](https://img.shields.io/badge/Runtime-WebView2-0ea5e9)
![License](https://img.shields.io/badge/License-MIT-green)

</div>

---

## ✨ 为什么重构为原生 Rust？

传统 Electron + 浏览器扩展方案动辄 **150 MB+ 安装包**、常驻内存占用高、外置扩展易失效且容易与系统代理冲突导致验证码无限转圈。

**BossHelper** 已全面使用 **原生 Rust (`tao` + `wry` + `reqwest` + `tray-icon`)** 重写桌面宿主与自动化核心，彻底移除了 4.65 MB 遗留 Vue/Nuxt/PDF.js 臃肿脚本：

| 对比维度 | 遗留 Electron + 扩展版 | **原生 Rust 重构版 (当前)** |
| :--- | :--- | :--- |
| 单文件体积 | ~150 MB+ | **~3.1 MB（零外置 DLL，内嵌 WebView2Loader）** |
| 启动速度 | 3 ~ 5 秒 | **< 0.5 秒冷启动** |
| 多平台并发 | 单页切换易断流 | **10 大平台标签页并发保活 + 后台挂机** |
| 代理与验证码 | 代理冲突易转圈 | **智能分流：国内平台直连，AI / 领英 / GitHub 走系统代理** |
| 隐私与安全 | 依赖第三方中转 | **纯本地持久化存储，API Key 与简历绝不上传第三方** |

---

## 🚀 核心功能一览

### 1. 10 大求职平台一排展开 · 并行保活投递
顶部采用 **Apple HIG 风格单栏标签栏**（已移除老式 Windows 菜单栏），打开的平台后台常驻保活，可同时在多个平台并行投递：
- **国内主流直投**：BOSS 直聘、猎聘、智联招聘、脉脉、拉勾、国聘、应届生求职网、前程无忧（51Job）
- **海外与远程高薪**：
  - **领英 LinkedIn**：独立海外 `WebContext` 自动走系统代理，内置**防封半自动模式**（AI 筛岗 + 高亮匹配 + 人工确认 `Easy Apply`）
  - **🌐 GitHub / 远程岗聚合**：原生 Rust 并发聚合 **GitHub 精选真人招聘仓**（`rebase-network/who-is-hiring`、`greatghoul/remote-working`、`ruanyf/weekly`）+ **V2EX 酷工作** + **RemoteOK 美元远程岗**，自动过滤 Bug 单噪音

### 2. 三层防误投 + BOSS 薪资解码
- **智能模糊匹配**：输入 `前端开发` 自动模糊兼容 `前端 / Web / H5 / Vue / React / TypeScript / JavaScript / 小程序 / UniApp / 全栈` 等同方向岗位；
- **BOSS 私有字体薪资解码**：自动解码 BOSS 直聘 Unicode 私有区加密字体（`U+E031 ~ U+E03A`）并被动缓存明文接口元数据，精准执行**最低月薪下限**、**猎头标志 (`goldHunter`)** 与 **外包 / 大厂 Free 岗** 拦截；
- **吸顶工具栏 + `Esc` 极速急停**：顶部控制栏始终吸顶，运行中随时点击或按 **`Esc`** 键 0.1 秒内立即停止；勾选「自动翻页续投」支持自动翻下一页与多轮续投。

### 3. 独立「🤖 AI / 高德」全局中心（一次配置，10 平台共用）
- **全局 AI 模型管理**：内置 DeepSeek、豆包方舟、本地 Ollama 预设与 **🔌 一键连通性测试**，支持配置 **个人求职偏好 / 红线**（如拒绝单休/大小周/驻场外包），AI 筛岗打分与写打招呼语时自动把关；
- **原生高德地图通勤筛选**：纯 Rust 地理编码 + Haversine 直线距离 + 公交地铁/驾车耗时测算，支持输入任意地址 **📍 实时测算测试**；
- **主简历读取与解析**：支持 **🔄 一键读取 BOSS 在线/附件简历** 与 **📂 本地导入 `.pdf` / `.docx` / `.txt` / `.md` 附件简历**（纯 Rust 原生解析，不依赖外部软件）；
- **高频 JD 统计 → AI 优化简历 & A4 PDF 导出**：自动记录每次投递岗位的完整招聘要求（JD），统计高频技能排行，一键生成 **AI 简历诊断优化建议** 与 **高命中率 A4 PDF 简历**（严格基于真实经历，绝不虚构）。

### 4. 「📊 总览与台账」· 跨平台防重投 & 面试押题
- **跨平台同公司自动去重**：在 BOSS 投过的公司，切到猎聘 / 智联 / 脉脉自动标出 `✓ 已投过` 并跳过；
- **全量已投递公司台账**：支持实时搜索、按平台筛选、按公司去重查看、展开查看完整 JD、一键复制公司清单、**📥 导出 Excel (CSV)**（带 UTF-8 BOM 不乱码）；
- **台账一键「🎯 AI 面试押题」**：点击任意已投递公司，结合该公司真实 JD 与您的主简历生成高频技术深挖题、项目追问与答题思路；
- **系统级实用能力**：全局老板键 **`Alt + Shift + B`** 一键隐藏/恢复、系统托盘后台挂机、防系统休眠、验证码弹窗蜂鸣提醒、`.zip` 一键全量备份与恢复。

---

## 🏗️ 架构概览

```mermaid
flowchart LR
    UI["Apple HIG 顶部标签栏 (src/tabs.rs)"] --> BOSS["BOSS 原生引擎 (src/boss_engine.rs)"]
    UI --> MP["多平台 AI 助手 (src/multi_platform.rs)"]
    UI --> RH["GitHub / V2EX / RemoteOK (src/remote_hub.rs)"]
    UI --> AIC["🤖 AI / 高德 / 简历中心 (src/ai_center.rs)"]
    UI --> DASH["📊 总览与台账 (src/dashboard.rs)"]

    BOSS & MP & RH & AIC & DASH --> HOST["Rust 桌面宿主 (src/desktop.rs)"]
    HOST --> AI["AI 代理与定制 PDF (src/ai_proxy.rs, src/pdf.rs)"]
    HOST --> AMAP["原生高德通勤服务 (src/amap.rs)"]
    HOST --> PARSER["PDF/DOCX 简历解析 (src/resume_parser.rs)"]
    HOST --> LEDGER["跨平台台账与去重 (src/app_settings.rs)"]
```

---

## 🛠️ 本地开发与构建

### 环境要求
- Windows 10 / 11（系统自带 Microsoft Edge WebView2 Runtime）
- Rust 工具链（推荐 `x86_64-pc-windows-gnu` 或 `msvc`，Rust 1.78+）

### 常用命令
```powershell
# 1. 运行全部单元测试（38 项）
cargo test

# 2. 开发模式运行
cargo run

# 3. 编译极小体积 Release 单文件可执行程序（约 3.1 MB）
cargo build --release
```

编译产物位于 `target\release\boss-helper.exe`，可直接单文件运行（已通过 `crates/webview2-com-sys` 内嵌 `WebView2Loader.dll`，无需携带额外 DLL）。

---

## 📦 项目目录说明

```text
BossHelper/
├── src/
│   ├── main.rs            # 单实例保护与程序入口
│   ├── desktop.rs         # tao/wry 窗口、多标签 WebView 生命周期与 IPC 路由
│   ├── tabs.rs            # Apple HIG 顶部标签栏与并发保活状态同步
│   ├── boss_engine.rs     # BOSS 直聘轻量原生引擎（薪资解码/模糊匹配/自动续投）
│   ├── multi_platform.rs  # 猎聘/智联/脉脉/拉勾/领英/国聘/应届生/51Job 助手
│   ├── remote_hub.rs      # GitHub 招聘 + V2EX + RemoteOK 原生聚合搜索
│   ├── ai_center.rs       # 全局 AI 模型、高德通勤与主简历优化中心
│   ├── dashboard.rs       # 投递总览、全局设置、台账检索、CSV 导出与面试押题
│   ├── ai_proxy.rs        # OpenAI 兼容协议代理、简历定制与面试押题
│   ├── amap.rs            # 高德地理编码与公交/驾车通勤测算
│   ├── resume_parser.rs   # 原生 PDF / DOCX / TXT 简历文本提取
│   ├── pdf.rs             # 无头浏览器 A4 PDF 渲染与原生保存对话框
│   ├── app_settings.rs    # 全局设置、跨平台去重台账与高频 JD 统计
│   └── ...                # proxy / storage / backup / dialogs / power_hotkey
├── crates/
│   └── webview2-com-sys/  # 补丁包：内嵌并自释放 WebView2Loader.dll
├── build.rs               # 图标生成脚本
└── Cargo.toml
```

---

## ⚠️ 免责声明

- 本项目仅供个人求职效率提升与学习交流使用，请遵守各招聘平台的用户协议与合理使用频率，建议开启随机投递间隔与每日上限保护。
- 所有简历内容、API Key 与投递台账均保存在您本机 `%APPDATA%\BossHelper` 目录，不经过任何作者服务器。
