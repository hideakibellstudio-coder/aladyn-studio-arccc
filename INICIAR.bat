@echo off
setlocal enabledelayedexpansion
title Aladyn Studio — ARCcC Digital Painting Desktop Host

if exist "C:\Program Files\nodejs\node.exe" (
    set "PATH=C:\Program Files\nodejs;%APPDATA%\npm;!PATH!"
)
if exist "%LOCALAPPDATA%\Programs\node\node.exe" (
    set "PATH=%LOCALAPPDATA%\Programs\node;!PATH!"
)
if exist "%USERPROFILE%\.cargo\bin" (
    set "PATH=%USERPROFILE%\.cargo\bin;!PATH!"
)

echo ========================================================
echo       ALADYN STUDIO - ARCcC DIGITAL PAINTING SUITE
echo ========================================================
echo.

where node >nul 2>nul
if %errorlevel% neq 0 (
    echo [ERRO] O Node.js nao foi encontrado no sistema!
    echo Para executar o Aladyn Studio, instale o Node.js em:
    echo https://nodejs.org/
    echo.
    pause
    exit /b 1
)

cd /d "%~dp0"

if not exist "node_modules\" (
    echo [INFO] Instalando dependencias do projeto...
    call npm install
    if %errorlevel% neq 0 (
        echo [ERRO] Falha ao instalar dependencias npm.
        pause
        exit /b 1
    )
)

echo Selecione o modo de execucao:
echo [1] Executar no Navegador / Modo Web (Vite Port 3000)
echo [2] Executar Aplicativo Desktop Nativo (Tauri v2 com Huion Direta)
echo [3] Compilar Executavel .EXE de Producao (Tauri Build)
echo.
set /p OPCAO="Digite a opcao desejada (1, 2 ou 3) [padrao 2]: "

if "%OPCAO%"=="" set OPCAO=2
if "%OPCAO%"=="1" goto RUN_WEB
if "%OPCAO%"=="2" goto RUN_DESKTOP
if "%OPCAO%"=="3" goto BUILD_DESKTOP

echo Opcao invalida, iniciando modo desktop...
goto RUN_DESKTOP

:RUN_WEB
echo.
echo [OK] Iniciando servidor web do motor...
start /min "Aladyn Studio Server" cmd /c "npm run dev"
ping -n 3 127.0.0.1 >nul
start http://localhost:3000
goto RUNNING

:RUN_DESKTOP
echo.
echo [OK] Iniciando aplicativo desktop nativo...
where cargo >nul 2>nul
if %errorlevel% neq 0 (
    echo [AVISO] Rust/Cargo nao foi detectado no PATH do Windows.
    echo Baixe o instalador do Rust em https://rustup.rs/ para compilar nativamente.
    echo Alternando para inicializacao web segura...
    goto RUN_WEB
)
call npm run desktop:dev
goto END

:BUILD_DESKTOP
echo.
echo [INFO] Compilando executavel .EXE standalone de producao...
where cargo >nul 2>nul
if %errorlevel% neq 0 (
    echo [ERRO] Rust/Cargo nao encontrado. Instale o Rust em https://rustup.rs/
    pause
    exit /b 1
)
call npm run desktop:build
echo.
echo [SUCESSO] O arquivo executavel foi gerado em:
echo src-tauri\target\release\aladyn-studio-desktop.exe
pause
goto END

:RUNNING
echo ========================================================
echo  Aladyn Studio em execucao!
echo  Para encerrar o servidor, feche esta janela.
echo ========================================================
echo.
pause >nul
taskkill /fi "WINDOWTITLE eq Aladyn Studio Server*" /f >nul 2>&1

:END
exit /b 0