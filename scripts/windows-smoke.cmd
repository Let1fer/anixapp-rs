@echo off
rem Самопроверка на Windows (этап W, docs/PLAYER.md). Лежит рядом с
rem AnixApp-smoke.exe — отладочной сборкой с ?smoke=1 (CLAUDE.md, «Windows»).
rem Переменные — те же, что ставит scripts/smoke.sh на маке:
rem   ANIX_SMOKE=1          фикстура видео и выключатель сети
rem   ANIX_SECRETS=off      без входа, secrets.json не трогается
rem   ANIX_NATIVE_CONTROLS  0 — своя панель плеера, 1 — родные контролы
rem Запуск:  windows-smoke.cmd        своя панель
rem          windows-smoke.cmd native родные контролы
chcp 65001 >nul
set ANIX_SMOKE=1
set ANIX_SECRETS=off
set ANIX_NATIVE_CONTROLS=0
set NAME=panel
if /i "%~1"=="native" (
  set ANIX_NATIVE_CONTROLS=1
  set NAME=native
)
set LOGS=%LOCALAPPDATA%\com.anixapp.rs\logs
if exist "%LOGS%\AnixApp.log" del /q "%LOGS%\AnixApp.log"
echo Самопроверка (%NAME%): окно будет само ходить по экранам 6-10 минут и закроется в конце.
"%~dp0AnixApp-smoke.exe"
copy /y "%LOGS%\AnixApp.log" "%~dp0AnixApp-%NAME%.log" >nul
echo Готово: %~dp0AnixApp-%NAME%.log
pause
