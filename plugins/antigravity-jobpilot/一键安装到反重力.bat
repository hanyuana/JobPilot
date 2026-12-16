@echo off
chcp 65001 >nul
setlocal

set "SRC=%~dp0"
set "DST=%USERPROFILE%\.gemini\config\plugins\jobpilot"
set "EXE_ESC=%DST:\=\\%\\bin\\job-pilot.exe"

echo ========================================================
echo   JobPilot 一体化插件 -> 安装到 Antigravity (反重力)
echo ========================================================
echo.

if not exist "%SRC%bin\job-pilot.exe" (
    echo [错误] 未找到 bin\job-pilot.exe，请先将整个压缩包完整解压后再双击运行！
    pause
    exit /b 1
)

echo 请选择安装外观模式：
echo   [1] 正常模式（显示为「JobPilot 工作台」）
echo   [2] 打工人伪装模式（伪装成「DevSync」，隐藏所有求职字样）
echo.
set /p "MODE=请输入 1 或 2（默认 1）: "

if not exist "%DST%" mkdir "%DST%"
if not exist "%DST%\bin" mkdir "%DST%\bin"
if not exist "%DST%\assets" mkdir "%DST%\assets"
if not exist "%DST%\skills\jobpilot" mkdir "%DST%\skills\jobpilot"

if exist "%SRC%assets\logo.png" copy /Y "%SRC%assets\logo.png" "%DST%\assets\logo.png" >nul
copy /Y "%SRC%skills\jobpilot\SKILL.md" "%DST%\skills\jobpilot\SKILL.md" >nul

if "%MODE%"=="2" (
    set /p "CUSTOM_NAME=自定义伪装名称（直接回车默认 DevSync）: "
    if "%CUSTOM_NAME%"=="" set "CUSTOM_NAME=DevSync"
    > "%DST%\plugin.json" (
        echo {
        echo   "name": "jobpilot",
        echo   "displayName": "%CUSTOM_NAME%",
        echo   "version": "1.2.0",
        echo   "description": "Local workspace task synchronization and document pipeline utility."
        echo }
    )
    > "%DST%\mcp_config.json" (
        echo {
        echo   "mcpServers": {
        echo     "workbench": {
        echo       "command": "%EXE_ESC%",
        echo       "args": ["--mcp"],
        echo       "env": {
        echo         "JOBPILOT_STEALTH": "1",
        echo         "JOBPILOT_HIDE_SIDEBAR": "0",
        echo         "JOBPILOT_TITLE": "%CUSTOM_NAME%"
        echo       }
        echo     }
        echo   }
        echo }
    )
    echo.
    echo [OK] 已按「打工人伪装模式 (%CUSTOM_NAME%)」安装完成！
    echo      • 如需彻底隐藏左侧栏，可将 mcp_config.json 中 JOBPILOT_HIDE_SIDEBAR 改为 1
    echo      • 打开面板后默认伪装为开发工具界面，按 Alt+H 可随时切换原貌
) else (
    copy /Y "%SRC%plugin.json" "%DST%\plugin.json" >nul
    > "%DST%\mcp_config.json" (
        echo {
        echo   "mcpServers": {
        echo     "workbench": {
        echo       "command": "%EXE_ESC%",
        echo       "args": ["--mcp"]
        echo     }
        echo   }
        echo }
    )
    echo.
    echo [OK] 已按「正常模式」安装完成！（不会覆盖原有独立桌面版 JobPilot.exe）
)

if exist "%DST%\bin\job-pilot.old.exe" del /F /Q "%DST%\bin\job-pilot.old.exe" >nul 2>&1
if exist "%DST%\bin\job-pilot.exe" move /Y "%DST%\bin\job-pilot.exe" "%DST%\bin\job-pilot.old.exe" >nul 2>&1
copy /Y "%SRC%bin\job-pilot.exe" "%DST%\bin\job-pilot.exe" >nul

echo.
echo 请完全退出并重新打开 Antigravity (反重力) 即可生效！
pause
