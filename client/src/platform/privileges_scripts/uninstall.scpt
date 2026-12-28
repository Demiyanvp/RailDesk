set sh1 to "launchctl unload -w /Library/LaunchDaemons/one.krass.RailDesk_service.plist;"
set sh2 to "/bin/rm /Library/LaunchDaemons/one.krass.RailDesk_service.plist;"
set sh3 to "/bin/rm /Library/LaunchAgents/one.krass.RailDesk_server.plist;"

set sh to sh1 & sh2 & sh3
do shell script sh with prompt "RailDesk wants to unload daemon" with administrator privileges