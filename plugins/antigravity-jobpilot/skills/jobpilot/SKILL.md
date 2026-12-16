---
name: jobpilot
description: 连接本机 JobPilot 求职工作台（MCP），支持打开可视化工作台面板、远程遥控 BOSS 自动投递与 AI 自动回复 HR、查询投递统计与求职漏斗 CRM、筛选公司/岗位 JD、更新面试阶段、汇总高频 JD 趋势、读写主简历、一键导出 A4 PDF 简历以及管理屏蔽黑名单。
---

# JobPilot 求职工作台（Antigravity 一体化插件）

## 可用工具
- `jobpilot_open_workbench`：打开可视化求职工作台（左侧导航栏全屏 / 右侧边栏）。
- `jobpilot_control_app`：远程遥控内嵌的 JobPilot 引擎：
  - `launch`：唤起窗口扫码登录 BOSS / 猎聘 / 智联；
  - `start_boss_delivery`：一键开启 BOSS 自动投递（可指定 `maxPerRun`）；
  - `stop_boss_delivery`：紧急停止投递；
  - `start_hr_auto_reply` / `stop_hr_auto_reply`：开启或暂停 BOSS 聊天页 AI 自动回复 HR。
- `jobpilot_get_stats` / `jobpilot_list_deliveries` / `jobpilot_update_stage`：查看与更新求职漏斗 CRM。
- `jobpilot_get_jd_trends` / `jobpilot_get_resume` / `jobpilot_save_resume` / `jobpilot_export_resume_pdf`：基于高频 JD 优化主简历并导出 A4 PDF。
- `jobpilot_manage_blacklist`：管理自定义屏蔽公司/关键词黑名单。
