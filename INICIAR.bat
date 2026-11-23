@echo off
setlocal
title Aladyn Studio - ARCcC Native Desktop

if exist "C:\Program Files\nodejs\node.exe" (
    set "PATH=C:\Program Files\nodejs;%APPDATA%\npm;%PATH%"
)
if exist "%LOCALAPPDATA%\Programs\node\node.exe" (
    set "PATH=%LOCALAPPDATA%\Programs\node;%PATH%"
)
if exist "%USERPROFILE%\.cargo\bin" (
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
)

cd /d "%~dp0"

echo ========================================================
echo       ALADYN STUDIO - ARCcC NATIVE DESKTOP
echo ========================================================
echo.
echo Este projeto executa exclusivamente pelo host Tauri v2.
echo Vite e utilizado apenas internamente pelo Tauri.
echo.

where node >nul 2>nul
if errorlevel 1 (
    echo [ERRO] Node.js nao encontrado. Instale Node.js LTS.
    pause
    exit /b 1
)

where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERRO] Rust/Cargo nao encontrado no PATH.
    echo O modo web alternativo foi removido. O Aladyn exige Tauri.
    echo Instale Rust pelo rustup: https://rustup.rs/
    pause
    exit /b 1
)

if not exist "node_modules\" (
    echo [INFO] Instalando dependencias do projeto...
    call npm install
    if errorlevel 1 (
        echo [ERRO] Falha ao instalar dependencias npm.
        pause
        exit /b 1
    )
)

echo Selecione a operacao Tauri:
echo [1] Executar aplicativo desktop (desenvolvimento)
echo [2] Compilar executavel desktop de producao
echo.
set "OPCAO=1"
set /p OPCAO="Digite 1 ou 2 [padrao 1]: "

if "%OPCAO%"=="1" goto RUN_DESKTOP
if "%OPCAO%"=="2" goto BUILD_DESKTOP

echo [ERRO] Opcao invalida.
pause
exit /b 1

:RUN_DESKTOP
echo.
echo [OK] Iniciando o Aladyn pelo host nativo Tauri...
call npm run desktop:dev
set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" (
    echo.
    echo [ERRO] O host Tauri encerrou com codigo %RESULT%.
    echo Nenhum runtime web ou motor alternativo sera iniciado.
    pause
)
exit /b %RESULT%

:BUILD_DESKTOP
echo.
echo [INFO] Compilando o executavel nativo Tauri...
call npm run desktop:build
set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" (
    echo.
    echo [ERRO] A compilacao Tauri falhou com codigo %RESULT%.
    pause
    exit /b %RESULT%
)
echo.
echo [SUCESSO] Executavel Tauri gerado em:
echo src-tauri\target\release\aladyn-studio-desktop.exe
pause
exit /b 0
