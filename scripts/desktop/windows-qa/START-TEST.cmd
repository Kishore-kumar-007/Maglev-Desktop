@echo off
setlocal EnableExtensions
cd /d "%~dp0" || (pause & exit /b 1)
:menu
echo.
echo ============================================================
echo Maglev Desktop - Windows Live Test R2B (Standard Account Only)
echo Close any running Maglev Desktop windows before running tests.
echo ============================================================
echo  1  Environment, prerequisites, and package integrity
echo  2  Automatic WebView2 startup diagnostic
echo  3  Interactive experimental WebView2 A and B
echo  4  Normal desktop GUI regression
echo  5  HTTP download, pause, resume, and restart recovery
echo  6  Torrent history restoration and scalability (513+ files)
echo  7  Bandwidth limits (HTTP global, alt-speed, torrent caps)
echo  8  Archive extraction and recovery (ZIP fixtures)
echo  9  Extended manual UI checklist and notes guide
echo 10  Collect and export sanitized results ZIP
echo  0  Exit
echo.
set "mode="
set /p "mode=Choose 0-10: "
if "%mode%"=="0" exit /b 0
set "valid="
for %%N in (1 2 3 4 5 6 7 8 9 10) do if "%mode%"=="%%N" set "valid=1"
if not defined valid (
    echo Invalid choice. Enter a number from 0 to 10.
    goto menu
)
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0run-qa.ps1" -Mode %mode%
echo.
echo Exit code: %errorlevel%. Review the timestamped folder under Results\.
echo Manual observations remain separate from automated reports.
pause
goto menu
