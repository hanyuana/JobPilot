# JobPilot 项目维护交接文档（致 WorkBuddy / 后续维护者）

> **最后更新**：2026-12-10  
> **当前分支与提交**：`main` @ `80b4d37`  
> **当前版本**：`Cargo.toml` 仍为 `1.1.0`；本地最新便携/安装包为 `dist/JobPilot-Portable-1.1.4.exe`（含 MQTT 心跳修复）。GitHub Release **仅发布到 `v1.1.0`**，`v1.1.1`~`v1.1.4` 全部只在本地 `dist/`，无对应 tag。  
> **GitHub 仓库**：`https://github.com/hanyuana/JobPilot`  
> **本地工作区**：`e:\edge\BossHelper`（原名 BossHelper，已彻底重写并更名为 **JobPilot**，所有历史 Electron 与 4.65MB 旧版 `boss.js` 均已清除）

---

## 一、项目定位与核心特性

**JobPilot** 是一款基于 **Rust + `tao` + `wry`（Windows WebView2）** 的轻量原生桌面求职工作台（单文件 EXE 约 4.4 MB，无 Electron 臃肿运行时）。

### 已实现的完整功能矩阵
1. **10 平台多标签同排并行**（`src/tabs.rs`、`src/desktop.rs`）：
   - 左侧 10 个求职平台 Tab：`BOSS 直聘`、`猎聘`、`智联招聘`、`脉脉`、`拉勾`、`领英 LinkedIn`、`🌐 GitHub/远程`（聚合 GitHub 招聘仓库 + V2EX + RemoteOK）、`国聘`、`应届生`、`前程无忧`
   - 右侧 2 个全局中心 Tab：`🤖 AI / 高德`、`📊 总览与台账`
   - 顶部栏右侧带静默 GitHub Release 更新检测胶囊（`#update-pill`）
2. **BOSS 直聘原生自动投递引擎**（`src/boss_engine.rs`）：
   - **固定悬浮顶栏**（`position: fixed`，仅在岗位列表/搜索页显示，进入 `/web/geek/chat` 和 `/web/geek/resume` 自动隐藏）
   - **多层硬过滤**：外包/Free 岗、校招/实习、防跨行业误投、猎头岗、不活跃 Boss、跨平台同公司去重、**目标岗位词智能模糊匹配**、**目标城市/地区双层硬过滤**（列表卡片 + `/wapi/` 元数据 + 右侧详情页地址二次校验）、**月薪区间（最低 ~ 最高 K，内置 BOSS 私有字体 `U+E031..U+E03A` 解密）**
   - **高德地图通勤过滤**：直线距离 + 实时通勤耗时测算（由 Rust 后端 `src/amap.rs` 调用高德 API）
   - **AI 智能打分筛选**：结合主简历 + 个人红线/偏好 Prompt 评分
   - **官方同源 `POST /wapi/zpgeek/friend/add.json` 直投**（带 `Zp_token: bst` 与 `120位BOSS` 提醒自动确认，参数缺失时回退 DOM 点击并轮询 4.5s，透出 BOSS 真实报错原因）
   - **AI 定制破冰招呼语全自动发送**：通过零依赖原生 **MQTT-over-WebSocket (`wss://ws6.zhipin.com/chatws`) + `TechwolfChatProtocol` Protobuf** 直接推送给 Boss（带 **20 秒 `PINGREQ` 心跳保活**，避免默认 15~28 秒投递间隔下通道被服务端按 keepalive=25s 断开）；同时写入本地台账、顶部 `💬 招呼语(N)` 面板，并在 BOSS 聊天页 `/web/geek/chat` 提供兜底一键/自动补发浮条
   - **单岗位定制 A4 PDF 简历**：一键按当前选中岗位 JD 定制并导出 A4 PDF
   - **防风控拟人节奏**：打开详情后模拟阅读滚动 + 随机间隔（默认 15~28 秒）+ 每连续投 10 个自动休息 25 秒 + 安全验证/上限弹窗自动暂停并聚焦提醒
3. **猎聘 / 智联 / 脉脉 / 拉勾 / 国聘 / 应届生 / 前程无忧 / 领英 多平台引擎**（`src/multi_platform.rs`）：
   - 右上角悬浮助手面板（`top: 74px; right: 20px`），支持目标岗位模糊匹配、**限制城市/地区**、月薪区间、外包/校招屏蔽、跨平台去重、AI 打分自动投递、自动翻页；领英采用防封半自动保护模式
4. **独立「🤖 AI / 高德中心」**（`src/ai_center.rs`、`src/ai_proxy.rs`、`src/resume_parser.rs`）：
   - 支持 **🐦 本地 Magpie** 一键自动发现（默认 `http://127.0.0.1:3425/v1`，自动读取 `~\.workbuddy\models.json` 与实时 `/v1/models`，本地地址允许空 `api_key`），兼容 DeepSeek、豆包、Ollama 及任意 OpenAI 兼容接口
   - 统一维护 **主简历**：支持读取 BOSS 在线/附件 PDF 简历、导入本地 PDF/DOCX/TXT（`pdf-extract 0.7`）、**🪄 AI 一键自动改写并更新主简历（带撤销恢复上一版）**、**💬 多轮 AI 简历精修对话**、**📄 生成高频优化版 A4 PDF**
5. **独立「📊 总览与台账」**（`src/dashboard.rs`、`src/app_settings.rs`）：
   - 今日/历史投递统计、按平台进度条、全平台已投公司台账（含**时间、平台、公司、薪资范围、岗位、AI 招呼语、JD 招聘要求**）、每条记录支持 **🎯 AI 面试押题**、一键导出 Excel (CSV)
   - **⏰ 定时分批挂机投递**（后台每 30 秒巡检，默认 `09:40, 14:30`，单批上限 20 份，到点自动唤醒 BOSS 并调用 `window.__BH_START_SCHEDULED_RUN__(maxPerRun)`）
   - 全局代理策略、防休眠开关、自定义黑名单、数据备份/恢复、打开数据目录、创建桌面快捷方式（均已从旧 Win32 顶部菜单栏迁移至此处）

---

## 二、目录与核心源码模块说明

| 文件 | 大小 | 职责说明 |
| --- | --- | --- |
| `src/main.rs` | ~3 KB | 程序入口：单实例锁、运行日志初始化、启动桌面主循环 |
| `src/desktop.rs` | ~107 KB | **核心中枢**：主窗口与多 WebView2 管理、顶部 Tab 切换、全平台 IPC 路由、后台定时投递调度器（30s ticker）、GitHub Release 静默更新检测、系统托盘菜单 |
| `src/boss_engine.rs` | ~88 KB | **BOSS 直聘前端注入引擎**（纯原生 JS 字符串 `NATIVE_BOSS_ENGINE_JS`）：顶栏 UI、过滤规则、`/wapi/` 被动缓存、`POST /friend/add.json` 直投、原生 MQTT WebSocket 自动发 AI 招呼语、聊天页补发浮条 |
| `src/multi_platform.rs` | ~37 KB | 猎聘/智联/脉脉/拉勾/领英/国聘/应届生/前程无忧 统一注入脚本与 AI 自动投递引擎 |
| `src/ai_proxy.rs` | ~46 KB | Rust 侧 AI 网关：支持 OpenAI 兼容接口、本地 Magpie 发现、岗位打分、招呼语生成、简历诊断/一键改写/多轮对话、面试押题、A4 PDF HTML 模板生成 |
| `src/dashboard.rs` | ~32 KB | 「📊 总览与台账」内嵌 HTML/JS 页面 |
| `src/ai_center.rs` | ~28 KB | 「🤖 AI / 高德中心」内嵌 HTML/JS 页面 |
| `src/remote_hub.rs` | ~24 KB | 「🌐 GitHub/远程」聚合页（GitHub 招聘 Issues + V2EX + RemoteOK，带噪音过滤） |
| `src/app_settings.rs` | ~20 KB | `AppSettings`（AI/高德/代理/定时配置）与 `DeliveryLedger`（投递台账、去重、高频 JD 词频统计、CSV 导出） |
| `src/tabs.rs` | ~13 KB | 顶部标签栏 HTML/JS 与 `PlatformTab` 枚举定义 |
| `src/url_policy.rs` | ~13 KB | 各平台 URL 白名单、OAuth 登录放行、弹窗拦截与 UA 清洗 |
| `src/proxy.rs` | ~10 KB | Windows 系统代理读取与 WebView2 代理启动参数构造 |
| `src/amap.rs` | ~9 KB | 高德地理编码 + 公交/驾车/步行通勤耗时与直线距离测算 |
| `src/bridge.rs` | ~9 KB | 前端 `window.ipc.postMessage` 到 Rust `IpcRequest` 的反序列化与脚本装配 |
| `src/pdf.rs` | ~8 KB | 调用系统 Edge/Chrome headless 将 HTML 渲染为 A4 PDF |
| `src/resume_parser.rs` | ~5 KB | 本地 PDF / DOCX / TXT 简历文本提取 |
| `crates/webview2-com-sys` | 本地 patch | 修复 Windows GNU 工具链（`x86_64-pc-windows-gnu`）下 WebView2 COM 绑定编译问题（见 `Cargo.toml` `[patch.crates-io]`） |
| `.github/workflows/release.yml` | ~2 KB | 推送 `v*` 标签自动在 `windows-latest` 测试、编译、打包并发布 GitHub Release |

---

## 三、关键红线与踩坑记录（维护必读！）

1. **国内招聘平台严禁走代理（防风控红线）**：
   - `src/desktop.rs` 与 `src/proxy.rs` 强制所有国内招聘平台 WebView2 附带 `--no-proxy-server`（纯直连）。
   - **仅领英（LinkedIn）WebView2 和 Rust 后台 AI / GitHub HTTP 请求**使用系统代理。切勿修改导致 BOSS/猎聘/智联误走代理端口，否则几分钟内就会触发 BOSS 风控。
2. **用户数据目录保持 `%APPDATA%\BossHelper`（零数据丢失兼容）**：
   - 虽然应用已更名为 **JobPilot**，但持久化数据目录故意保持在 `%APPDATA%\BossHelper\` 下（`app-settings.json`、`delivery-ledger.json`、`storage.json`），确保老用户升级后 40+ 条 JD 台账、AI Key、主简历全部无损保留。**不要随意更改此路径**。
3. **BOSS 直聘直投接口必须是 `POST`**：
   - `/wapi/zpgeek/friend/add.json` 必须使用 `method: 'POST'` + `headers: { 'Zp_token': bst }`（`GET` 会被 BOSS 拒绝）。
   - `/wapi/zpgeek/job/detail.json` 返回结构中，`securityId` 在顶层 `zpData.securityId`，岗位 ID 在 `zpData.jobInfo.encryptId`，Boss ID 在 `zpData.bossInfo.encryptBossId`。
4. **WebView2 `init_script` 体积单测阈值**：
   - `src/bridge.rs` 中 `test_load_default_and_embedded_extension_bundle` 有断言 `assert!(init_script.len() < 200_000)`（用于防止引入臃肿第三方包）。如果后续显著扩充 `boss_engine.rs` / `multi_platform.rs`，记得同步关注此测试。
5. **本地编译环境说明**：
   - 本机为 Windows + PowerShell 5.1（不支持 `&&` 链式命令，需用 `;` 与 `$LASTEXITCODE`）+ Rust `x86_64-pc-windows-gnu`。
   - `Cargo.toml` 中的 `[patch.crates-io] webview2-com-sys = { path = "crates/webview2-com-sys" }` 是 GNU 工具链正常编译所必需的，请勿删除。
6. **本地 Magpie 网关集成**：
   - 用户本机安装了 Magpie（`E:\magpie\magpie.exe`），默认暴露 OpenAI 兼容网关 `http://127.0.0.1:3425/v1`，模型配置位于 `~\.workbuddy\models.json`。`src/ai_proxy.rs` 中的 `discover_local_magpie()` 已支持自动发现，且允许 `127.0.0.1` / `localhost` 留空 `api_key`。
7. **Dashboard 保存设置时不可覆盖 AI / 高德配置**：
   - `src/desktop.rs` 处理 Dashboard `save_settings` 时，务必保留原 `settings.ai` 和 `settings.amap` 字段（Dashboard 页面表单不包含 AI/高德字段）。
8. **版本号与 Release 必须绑定，且更新检测只比对「不相等」**：
   - `src/desktop.rs` 中更新判断用的是 `remote_ver != cur`（不做大小比较）。若只把 `Cargo.toml` 升到 `1.2.0` 却**没有**同步发布 `v1.2.0` Release，线上最新仍是 `v1.1.0`，客户端会把它当成「发现新版本」弹出降级提示。
   - 因此升版本号必须与 `git tag` + 推送 CI 发布在同一次操作里完成；只做本地打包时，**保持 `Cargo.toml` 不动**，仅递增 `dist/` 文件名（如 `1.1.4`）。

---

## 四、常用开发、测试与发版命令（Windows PowerShell）

### 1. 运行全部单元测试（当前 38/38 通过，0 警告）
```powershell
cargo test
```

### 2. 编译 Release 单文件二进制
```powershell
cargo build --release
# 产物：target\release\job-pilot.exe
```

### 3. 本地打包到 `dist/`（建议每次改完递增小版本号，避免覆盖运行中的 exe）
```powershell
$ver = "1.1.4"
New-Item -ItemType Directory -Force -Path "dist\JobPilot-$ver-win-x64" | Out-Null
Copy-Item -Force "target\release\job-pilot.exe" "dist\JobPilot-Portable-$ver.exe"
Copy-Item -Force "target\release\job-pilot.exe" "dist\JobPilot-Setup-$ver.exe"
Copy-Item -Force "target\release\job-pilot.exe" "dist\JobPilot-$ver-win-x64\JobPilot.exe"
Copy-Item -Force "README.md" "dist\JobPilot-$ver-win-x64\README.md"
Compress-Archive -Path "dist\JobPilot-$ver-win-x64\*" -DestinationPath "dist\JobPilot-$ver-win-x64.zip" -Force
```

### 4. 发布新版本到 GitHub Release（自动触发 CI 构建或手动 `gh release`）
```powershell
# 1. 更新 Cargo.toml 中的 version（例如 1.1.3）并提交推送 main
git add -A
git commit -m "chore: bump version to 1.1.3"
git push origin main

# 2. 打 tag 并推送，自动触发 .github/workflows/release.yml 构建并发布 Release
git tag v1.1.3
git push origin v1.1.3
```

---

## 五、当前状态与建议后续维护方向

### 当前待收尾小项
- `Cargo.toml` 版本号仍为 `1.1.0`，而 `main` 分支已包含 `1.1.1`~`1.1.4` 的多项增强。下次发版时建议直接将 `Cargo.toml` 升至 **`1.2.0`**、打 `v1.2.0` 标签并发布 GitHub Release（三条动作必须同一批完成，理由见「红线 8」）。
- GitHub 目前只有 `v1.0.0` / `v1.1.0` 两个 Release，`v1.1.1`~`v1.1.4` 的修复只有本地 `dist/` 产物，仓库里没有 tag，CI 也从未构建过这几个版本。

### 推荐优先迭代项
1. **实测 BOSS MQTT 心跳效果（已实现，待真机验证）**：
   - 已加入 20s `PINGREQ (0xC0 0x00)` 心跳、`onclose/onerror` 停表并清空 `pendingAcks`、发送前 `readyState` 复检。下一步需要在真实账号下连续投递 20+ 个岗位，确认不再出现「等待 BOSS 签收超时」与静默断线重连。
2. **猎聘 / 智联等平台的 AI 破冰招呼语同步**：
   - 目前只有 BOSS 直聘在投递后自动发 AI 招呼语并回写台账 `greeting` 字段，后续可将多平台助手的 AI 招呼语也打通回写。
3. **清理 `dist/` 历史旧产物**：
   - `dist/` 目录为本地打包输出（不纳入 git），其中残留了早期 `BossHelper-0.5.2` 与 `JobPilot-1.0.0` 旧文件，可按需清理。
4. **UI 与细节打磨**：
   - 可参考全局 `apple-design` 规范持续优化顶部标签栏与弹窗的紧凑布局与深色模式适配。
