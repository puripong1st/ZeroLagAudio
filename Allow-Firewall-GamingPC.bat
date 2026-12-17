@echo off
:: Run ONCE on the Gaming PC (Admin) so OBS Laptop can reach Web Control (:48180) and UDP Handshake (48100-48101)
net session >nul 2>&1
if %errorlevel% neq 0 (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
netsh advfirewall firewall delete rule name="ZeroLagAudio Web Control" >nul 2>&1
netsh advfirewall firewall delete rule name="ZeroLagAudio Sender UDP" >nul 2>&1
netsh advfirewall firewall add rule name="ZeroLagAudio Web Control" dir=in action=allow protocol=TCP localport=48180 profile=any
netsh advfirewall firewall add rule name="ZeroLagAudio Sender UDP" dir=in action=allow protocol=UDP localport=48100-48101 profile=any
echo [OK] Firewall opened on Gaming PC (TCP 48180 + UDP 48100-48101 on Private & Public LAN)!
pause
