@echo off
rem Double-click to install or update Tenant Toolkit on this PC.
rem Extra options are passed through, e.g.  install.cmd -NoBump   or   install.cmd -Version 1.0.0
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\install.ps1" %*
echo.
pause
