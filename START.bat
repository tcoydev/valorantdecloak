@echo off
:: Valorant Decloak'u başlatır (gerekirse önce derler).
cd /d "%~dp0"
set EXE=rust-app\target\release\valorant-decloak.exe
if not exist "%EXE%" call BUILD.bat || exit /b 1
start "" "%EXE%"
