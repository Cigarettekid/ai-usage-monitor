@echo off
rem Removes AI Usage Monitor and its settings from this PC.
rem Deletes only the files named below. A folder is removed only when it is
rem empty, so anything else you keep next to the program is left alone.
setlocal DisableDelayedExpansion
title Remove AI Usage Monitor
for %%I in ("%~dp0.") do set "DIR=%%~fI"
set "AUM_EXE=%DIR%\AI Usage Monitor.exe"
if not defined LOCALAPPDATA (
  echo Could not find your settings folder. Nothing was removed.
  pause
  exit /b 1
)
set "CFG=%LOCALAPPDATA%\AI Usage Monitor"
set "WORK=%LOCALAPPDATA%\AIUsageMonitor"

echo This removes AI Usage Monitor from this PC:
echo.
if exist "%AUM_EXE%" (
  echo   Program:  "%AUM_EXE%"
) else (
  echo   Program:  not found next to this file, so only settings are removed.
  echo             If you opened this from inside the zip, unzip it first.
)
echo   Settings: "%CFG%"
echo.
echo Claude Code, Codex and Antigravity are not changed.
echo.
set "ANSWER="
set /p "ANSWER=Type Y and press Enter to remove it, or just press Enter to cancel: "
if /i not "%ANSWER%"=="Y" (
  echo Cancelled. Nothing was removed.
  pause
  exit /b 0
)

rem Close this copy of the widget. Stop if a copy in another folder is running.
powershell -NoProfile -Command "$e=$env:AUM_EXE; $all=@(Get-Process 'AI Usage Monitor' -ErrorAction SilentlyContinue | Where-Object { $_.Path }); if ($all | Where-Object { $_.Path -ne $e }) { exit 2 }; foreach ($p in $all) { taskkill /PID $p.Id | Out-Null; if (-not $p.WaitForExit(5000)) { $p.Kill(); [void]$p.WaitForExit(3000) } }; exit 0"
if errorlevel 2 (
  echo Another copy of AI Usage Monitor is running from a different folder.
  echo Quit it from its tray icon, then run this again. Nothing was removed.
  pause
  exit /b 1
)
if errorlevel 1 (
  echo Could not close the widget. Quit it from its tray icon, then run this again.
  echo Nothing was removed.
  pause
  exit /b 1
)

cd /d "%SystemRoot%"
if exist "%AUM_EXE%" del /f /q "%AUM_EXE%"
if exist "%AUM_EXE%" (
  echo Could not delete the program. It may still be running. Settings were kept.
  pause
  exit /b 1
)
for %%F in ("%CFG%\settings.txt" "%CFG%\ring-size.txt") do if exist "%%~F" del /f /q "%%~F"
if exist "%CFG%" rmdir "%CFG%" 2>nul
if exist "%WORK%\codex-workdir" rmdir "%WORK%\codex-workdir" 2>nul
if exist "%WORK%" rmdir "%WORK%" 2>nul
if exist "%DIR%\README.txt" findstr /b /c:"AI Usage Monitor " "%DIR%\README.txt" >nul && del /f /q "%DIR%\README.txt"

echo.
if exist "%CFG%" echo Kept because it still holds other files: "%CFG%"
echo AI Usage Monitor was removed. You can also delete the zip you downloaded.
rem Last step, on one line because this file deletes itself. Ending the script
rem returns to the starting folder, so leave it again before removing it.
(goto) 2>nul & cd /d "%SystemRoot%" & del /f /q "%~f0" & rmdir "%DIR%" 2>nul & pause
