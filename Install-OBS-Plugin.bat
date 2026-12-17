@echo off
:: Installs lan-audio-obs.dll into OBS Studio plugin directory
set "SRC=%~dp0lan-audio-obs.dll"
if not exist "%SRC%" set "SRC=%~dp0dist\lan-audio-obs.dll"
if not exist "%SRC%" (
    echo [ERROR] Could not find lan-audio-obs.dll next to this script or in dist\.
    pause
    exit /b 1
)
set "DST=C:\ProgramData\obs-studio\plugins\lan-audio-obs\bin\64bit"
mkdir "%DST%" 2>nul
copy /Y "%SRC%" "%DST%\lan-audio-obs.dll"
if %errorlevel% equ 0 (
    echo [OK] Installed lan-audio-obs.dll to:
    echo      %DST%\lan-audio-obs.dll
    echo Restart OBS Studio and add source: "ZeroLag Audio Receiver (Rust)"
) else (
    echo [ERROR] Could not copy lan-audio-obs.dll. Make sure OBS Studio is closed first.
)
pause
