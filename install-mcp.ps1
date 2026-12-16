<#
.SYNOPSIS
    一键将 JobPilot MCP Server (--mcp) 与求职专家 Skill 接入本机的 Antigravity / WorkBuddy / Codex。
.USAGE
    右键本文件选择「使用 PowerShell 运行」，或在终端执行：
    powershell -ExecutionPolicy Bypass -File .\install-mcp.ps1
#>

$ErrorActionPreference = "Stop"

# 1. 定位当前目录或 ~/.local/bin 中的 JobPilot 可执行文件
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$candidates = @(
    (Join-Path $scriptDir "JobPilot.exe"),
    (Join-Path $scriptDir "job-pilot.exe"),
    (Join-Path $scriptDir "target\release\job-pilot.exe"),
    (Join-Path $env:USERPROFILE ".local\bin\job-pilot.exe")
)
$srcExe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $srcExe) {
    Write-Host "未找到 JobPilot.exe，请将本脚本放在 JobPilot.exe 同目录下运行！" -ForegroundColor Red
    Read-Host "按回车键退出"
    exit 1
}

$binDir = Join-Path $env:USERPROFILE ".local\bin"
New-Item -ItemType Directory -Force -Path $binDir | Out-Null
$targetExe = Join-Path $binDir "job-pilot.exe"
$oldExe = Join-Path $binDir "job-pilot.old.exe"

if ($srcExe -ne $targetExe) {
    if (Test-Path $oldExe) { Remove-Item -Force $oldExe -ErrorAction SilentlyContinue }
    if (Test-Path $targetExe) { Move-Item -Force $targetExe $oldExe -ErrorAction SilentlyContinue }
    Copy-Item -Force $srcExe $targetExe
}
Write-Host "[OK] 已部署 MCP 核心程序: $targetExe" -ForegroundColor Green

$skillContent = @'
---
name: jobpilot
description: 连接本机 JobPilot 求职工作台（MCP），支持查询投递统计与求职漏斗 CRM、筛选公司/岗位 JD、更新面试阶段、汇总高频 JD 趋势、读写主简历、一键导出 A4 PDF 简历以及管理屏蔽黑名单。
---

# JobPilot 求职工作台助手

你已通过 `jobpilot` MCP Server 直接连接到用户本机的 JobPilot 求职数据库，与桌面端实时同步。

## 推荐工作流
1. 查看求职总览与漏斗：调用 `jobpilot_get_stats` / `jobpilot_open_workbench`。
2. 查询或更新面试进展：调用 `jobpilot_list_deliveries`、`jobpilot_update_stage`。
3. 按高频 JD 趋势精修简历并写回：先调用 `jobpilot_get_resume` 与 `jobpilot_get_jd_trends`，优化后调用 `jobpilot_save_resume` 写回，并可调用 `jobpilot_export_resume_pdf` 导出 A4 PDF。
4. 管理屏蔽公司黑名单：调用 `jobpilot_manage_blacklist`。
'@

function Upsert-JsonMcpConfig($jsonPath, $includeDisabled) {
    $dir = Split-Path -Parent $jsonPath
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $obj = $null
    if (Test-Path $jsonPath) {
        try { $obj = Get-Content -Raw -Encoding UTF8 $jsonPath | ConvertFrom-Json } catch { $obj = $null }
    }
    if (-not $obj) { $obj = [PSCustomObject]@{} }
    if (-not ($obj.PSObject.Properties.Name -contains "mcpServers")) {
        $obj | Add-Member -NotePropertyName "mcpServers" -NotePropertyValue ([PSCustomObject]@{})
    }
    $entry = if ($includeDisabled) {
        [PSCustomObject]@{ command = $targetExe; args = @("--mcp"); disabled = $false }
    } else {
        [PSCustomObject]@{ command = $targetExe; args = @("--mcp") }
    }
    if ($obj.mcpServers.PSObject.Properties.Name -contains "jobpilot") {
        $obj.mcpServers.jobpilot = $entry
    } else {
        $obj.mcpServers | Add-Member -NotePropertyName "jobpilot" -NotePropertyValue $entry
    }
    $obj | ConvertTo-Json -Depth 10 | Set-Content -Path $jsonPath -Encoding UTF8
}

# 2. 接入 Antigravity (反重力，支持左侧导航栏全屏工作台 UI)
$agyCfg = Join-Path $env:USERPROFILE ".gemini\config\mcp_config.json"
Upsert-JsonMcpConfig $agyCfg $false
Write-Host "[OK] 已接入 Antigravity (反重力): $agyCfg" -ForegroundColor Cyan

# 3. 接入 WorkBuddy (如已安装)
$wbDir = Join-Path $env:USERPROFILE ".workbuddy"
if (Test-Path $wbDir) {
    Upsert-JsonMcpConfig (Join-Path $wbDir "mcp.json") $true
    $wbSkillDir = Join-Path $wbDir "skills\jobpilot"
    New-Item -ItemType Directory -Force -Path $wbSkillDir | Out-Null
    Set-Content -Path (Join-Path $wbSkillDir "SKILL.md") -Value $skillContent -Encoding UTF8
    Write-Host "[OK] 已接入 WorkBuddy (连接器 + 技能): $wbDir" -ForegroundColor Cyan
}

# 4. 接入 Codex CLI (如已安装)
$codexDir = Join-Path $env:USERPROFILE ".codex"
if (Test-Path $codexDir) {
    $codexToml = Join-Path $codexDir "config.toml"
    $raw = if (Test-Path $codexToml) { Get-Content -Raw -Encoding UTF8 $codexToml } else { "" }
    if ($raw -notmatch "\[mcp_servers\.jobpilot\]") {
        $append = "`r`n[mcp_servers.jobpilot]`r`ncommand = '$targetExe'`r`nargs = [`"--mcp`"]`r`n"
        Add-Content -Path $codexToml -Value $append -Encoding UTF8
    }
    $codexSkillDir = Join-Path $codexDir "skills\jobpilot"
    New-Item -ItemType Directory -Force -Path $codexSkillDir | Out-Null
    Set-Content -Path (Join-Path $codexSkillDir "SKILL.md") -Value $skillContent -Encoding UTF8
    Write-Host "[OK] 已接入 Codex (MCP + 技能): $codexDir" -ForegroundColor Cyan
}

Write-Host "`n全部配置完成！请刷新或重启 Antigravity / WorkBuddy / Codex 即可使用 JobPilot 工作台。" -ForegroundColor Green
