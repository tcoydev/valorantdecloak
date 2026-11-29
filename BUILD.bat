@echo off
chcp 65001 >nul
:: Valorant Decloak'u kaynak koddan derler. Rust (rustup) ve MSVC Build Tools gerekir.
cd /d "%~dp0rust-app"
where cargo >nul 2>nul || (
    echo Rust bulunamadı. https://rustup.rs adresinden kurun.
    pause
    exit /b 1
)
cargo build --release || (
    echo Derleme başarısız oldu.
    pause
    exit /b 1
)
echo.
echo Hazır: rust-app\target\release\valorant-decloak.exe
