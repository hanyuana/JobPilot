<div align="center">

<img src="./assets/icon.png" width="96" height="96" alt="JobPilot Logo" />

# JobPilot · 原生 Rust 跨平台 AI 求职导航工作台

**3 MB 极速单文件桌面端 · 10 大求职平台并发保活 · 智能防误投 · 高德通勤筛选 · AI 简历优化 & 定制 A4 PDF**

![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![Version](https://img.shields.io/badge/Version-1.2.0-4F46E5)
![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?logo=windows)
![WebView2](https://img.shields.io/badge/Runtime-WebView2-06B6D4)
![MCP](https://img.shields.io/badge/MCP-Antigravity%20%7C%20WorkBuddy%20%7C%20Codex-00BEBD)
![License](https://img.shields.io/badge/License-MIT-green)

**[📥 前往 Releases 直接下载 Windows 安装包 / 绿色单文件 (v1.2.0)](https://github.com/hanyuana/JobPilot/releases/latest)**

</div>

---

## ✨ 为什么选择 JobPilot？

**JobPilot** 是一款使用 **纯原生 Rust (`tao` + `wry` + `reqwest` + `tray-icon`)** 打造的轻量级多平台 AI 求职桌面端（零 Electron 臃肿、零外置 DLL、单文件仅 **~3.1 MB**）：

| 特性维度 | 传统浏览器插件 / Electron 方案 | **JobPilot 原生 Rust 版 (v1.0.0)** |
| :--- | :--- | :--- |
| 安装包体积 | 150 MB+ | **~3.1 MB 单文件（内嵌 WebView2Loader）** |
| 冷启动速度 | 3 ~ 5 秒 | **< 0.5 秒** |
| 多平台并发 | 单页切换易断流 | **10 大平台标签页并发保活 + 托盘后台挂机** |
| 代理与验证码 | 代理冲突易转圈 | **智能分流：国内平台直连，AI / 领英 / GitHub 走系统代理** |
| 隐私安全 | 依赖云端中转 | **纯本地存储，简历与 API Key 绝不上传第三方** |

---

## 🚀 核心功能

### 1. 10 大求职平台一排展开 · 并发保活投递
顶部采用 **Apple HIG 风格极简单栏标签栏**，已打开的平台后台常驻保活，可同时在多个平台并行投递：
- **国内主流平台**：BOSS 直聘、猎聘、智联招聘、脉脉、拉勾、国聘、应届生求职网、前程无忧（51Job）
- **海外与远程高薪**：
  - **领英 LinkedIn**：独立海外 `WebContext` 自动跟随系统代理，内置 **防封半自动模式**（AI 筛岗 + 高亮匹配 + 人工确认 `Easy Apply`）
  - **🌐 GitHub / 远程岗聚合**：纯 Rust 并发聚合 **GitHub 精选真人招聘仓**（`rebase-network/who-is-hiring`、`greatghoul/remote-working`、`ruanyf/weekly`）+ **V2EX 酷工作** + **RemoteOK 美元远程岗**，自动过滤 Bug 单噪音

### 2. 三层防误投 + BOSS 私有字体薪资解码
- **智能模糊匹配**：输入 `前端开发` 自动模糊兼容 `前端 / Web / H5 / Vue / React / TypeScript / JavaScript / 小程序 / UniApp / 全栈` 等同方向岗位；
- **BOSS 薪资加密解码**：自动解码 BOSS 直聘 Unicode 私有区加密字体（`U+E031 ~ U+E03A`）并被动缓存明文接口元数据，精准拦截低于月薪下限、猎头（`goldHunter`）及外包 / 大厂 Free 岗；
- **吸顶工具栏 + `Esc` 极速急停**：顶部控制栏始终吸顶，运行中按 **`Esc`** 键 0.1 秒内急停；支持自动翻页与多轮自动续投。

### 3. 独立「🤖 AI / 高德」全局中心（一次配置，10 平台共用）
- **全局 AI 模型与个人红线**：内置 DeepSeek、豆包方舟、本地 Ollama 预设与 **🔌 一键连通性测试**，支持填写 **个人求职偏好 / 红线**（如拒绝单休/大小周/驻场外包），AI 筛岗打分与写打招呼语自动把关；
- **原生高德地图通勤筛选**：纯 Rust 地理编码 + Haversine 直线距离 + 公交地铁/驾车耗时测算，支持输入任意地址 **📍 实时测算测试**；
- **主简历一键读取与解析**：支持 **🔄 读取 BOSS 在线/附件简历** 与 **📂 本地导入 `.pdf` / `.docx` / `.txt` / `.md` 附件简历**（纯 Rust 原生解析）；
- **高频 JD 统计 → AI 优化简历 & A4 PDF**：自动记录每次投递岗位的完整招聘要求（JD），统计高频技能排行，一键生成 **AI 简历差距诊断优化建议** 与 **高命中率 A4 PDF 简历**（严格基于真实经历，绝不虚构）。

### 4. 「📊 总览与台账」· 求职漏斗 CRM & 一键面试押题
- **求职漏斗 CRM（v1.2.0 新增）**：投递台账全面升级为状态流转漏斗（`已投递 → HR已回 → 约面试 → 面试中 → 已拿Offer / 已淘汰`），自动统计回复率与约面进阶数，支持按阶段筛选与导出 Excel (CSV)；
- **🤖 BOSS 聊天页全自动回复 HR（v1.2.0 新增）**：定时巡检未读 HR 消息，结合个人 FAQ 与主简历自动真人语气回复、自动点击「发简历」、拒信自动静默不回；遇到**约面试/谈薪资**自动弹出 Windows 桌面通知并同步更新台账阶段；
- **跨平台同公司自动去重**：任意平台投递过的公司，切到其他平台自动标出 `✓ 已投过` 并跳过；
- **台账一键「🎯 AI 面试押题」**：针对任意已投递公司，结合真实 JD + 主简历生成核心技术深挖题、项目追问预测与反问面试官建议；
- **系统级特性**：全局老板键 **`Alt + Shift + B`**、系统托盘挂机、防系统休眠、验证码弹窗蜂鸣提醒、`.zip` 一键全量备份与恢复。

### 5. 🔌 独立插件包 & 标准 MCP Server（反重力 / WorkBuddy / Codex / Cursor）
Releases 同时提供**独立拆分、互不覆盖**的两种形态：
- **桌面独立版**（`JobPilot-Portable-*.exe` / `JobPilot-Setup-*.exe` / `JobPilot-*-win-x64.zip`）：传统双击即用的原生桌面客户端，zip 内附带 **`install-mcp.ps1`** 可一键接入 WorkBuddy / Codex / 反重力；
- **Antigravity 一体化插件包**（**`JobPilot-Antigravity-Plugin-*.zip`**）：专为反重力用户打造的开箱即用插件包（内置 `${PLUGIN_ROOT}/bin/job-pilot.exe` 引擎 + 图标 + 技能 + 可视化工作台 UI），**解压后双击 `一键安装到反重力.bat`** 即可在反重力左侧导航栏打开「JobPilot 工作台」，点击「启动/唤起桌面端」扫码登录 BOSS/猎聘/智联一次后，即可全程在反重力内一键远程投递、开启 AI 自动回复 HR、改简历、导出 A4 PDF 与做面试押题！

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
- Windows 10 / 11（系统内置 Microsoft Edge WebView2 Runtime）
- Rust 工具链（推荐 `x86_64-pc-windows-gnu` 或 `msvc`，Rust 1.78+）

```powershell
# 1. 运行全部单元测试（38 项）
cargo test

# 2. 开发模式运行
cargo run

# 3. 编译极小体积 Release 单文件（~3.1 MB）
cargo build --release
```

编译产物位于 `target\release\job-pilot.exe`，直接双击即可独立运行。

---

## ⚠️ 免责声明与致敬

- 本项目仅供个人求职效率提升与技术学习使用，请合理设置投递间隔与每日上限，遵守各招聘平台用户协议。
- 所有个人简历、API Key 与投递记录均仅保存在本机 `%APPDATA%` 本地目录，绝不经过任何第三方服务器。
- 早期原型灵感源自开源社区的 BossHelper 思路，现已 100% 使用 Rust 原生重构为全新的跨平台求职工作台 **JobPilot**。
