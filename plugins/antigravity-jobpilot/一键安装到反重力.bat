@echo off
chcp 65001 >nul
setlocal

set "SRC=%~dp0"
set "DST=%USERPROFILE%\.gemini\config\plugins\jobpilot"

echo ========================================================
echo   JobPilot 一体化插件 -> 安装到 Antigravity (反重力)
echo ========================================================
echo.
echo 插件源目录: %SRC%
echo 目标安装目录: %DST%
echo.

if not exist "%SRC%bin\job-pilot.exe" (
    echo [错误] 未找到 bin\job-pilot.exe，请先将整个压缩包完整解压后再双击运行！
    pause
    exit /b 1
)

if not exist "%DST%" mkdir "%DST%"
if not exist "%DST%\bin" mkdir "%DST%\bin"
if not exist "%DST%\assets" mkdir "%DST%\assets"
if not exist "%DST%\skills\jobpilot" mkdir "%DST%\skills\jobpilot"

copy /Y "%SRC%plugin.json" "%DST%\plugin.json" >nul
copy /Y "%SRC%mcp_config.json" "%DST%\mcp_config.json" >nul
if exist "%SRC%assets\logo.png" copy /Y "%SRC%assets\logo.png" "%DST%\assets\logo.png" >nul
copy /Y "%SRC%skills\jobpilot\SKILL.md" "%DST%\skills\jobpilot\SKILL.md" >nul

if exist "%DST%\bin\job-pilot.old.exe" del /F /Q "%DST%\bin\job-pilot.old.exe" >nul 2>&1
if exist "%DST%\bin\job-pilot.exe" move /Y "%DST%\bin\job-pilot.exe" "%DST%\bin\job-pilot.old.exe" >nul 2>&1
copy /Y "%SRC%bin\job-pilot.exe" "%DST%\bin\job-pilot.exe" >nul

echo [OK] 安装完成！（不会覆盖您原有的独立桌面版 JobPilot.exe）
echo.
echo 下一步使用方式：
echo   1. 打开或重启 Antigravity (反重力)
echo   2. 在左侧导航栏或右侧「+」边栏打开「JobPilot 工作台」
echo   3. 点击「启动/唤起桌面端」扫码登录 BOSS / 猎聘 / 智联一次即可全程在反重力内遥控！
echo.
pause
