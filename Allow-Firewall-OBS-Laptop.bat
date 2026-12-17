@echo off
:: Run ONCE on the Streaming Laptop (Admin) to allow ZeroLagAudio UDP 48100-48101 on ALL profiles (Private & Public Wi-Fi)
net session >nul 2>&1
if %errorlevel% neq 0 (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
netsh advfirewall firewall delete rule name="ZeroLagAudio OBS Receiver UDP" >nul 2>&1
netsh advfirewall firewall add rule name="ZeroLagAudio OBS Receiver UDP" dir=in action=allow protocol=UDP localport=48100-48101 profile=any
echo [OK] Firewall opened for ZeroLagAudio UDP 48100-48101 on BOTH Private and Public Wi-Fi!
pause
