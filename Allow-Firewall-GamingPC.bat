@echo off
:: Run ONCE on the Gaming PC (Admin) so OBS Laptop can reach the Web Control Panel (:48180)
net session >nul 2>&1
if %errorlevel% neq 0 (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
netsh advfirewall firewall delete rule name="ZeroLagAudio Web Control" >nul 2>&1
netsh advfirewall firewall add rule name="ZeroLagAudio Web Control" dir=in action=allow protocol=TCP localport=48180 profile=private
echo [OK] Firewall opened for ZeroLagAudio Web Control (TCP 48180 on Private LAN).
pause
