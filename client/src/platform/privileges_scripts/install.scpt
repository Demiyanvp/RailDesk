on run {daemon_file, agent_file, user}

  set sh1 to "echo " & quoted form of daemon_file & " > /Library/LaunchDaemons/one.krass.RailDesk_service.plist && chown root:wheel /Library/LaunchDaemons/one.krass.RailDesk_service.plist;"

  set sh2 to "echo " & quoted form of agent_file & " > /Library/LaunchAgents/one.krass.RailDesk_server.plist && chown root:wheel /Library/LaunchAgents/one.krass.RailDesk_server.plist;"

  set sh3 to "cp -rf /Users/" & user & "/Library/Preferences/one.krass.RailDesk/RailDesk.toml /var/root/Library/Preferences/one.krass.RailDesk/;"

  set sh4 to "cp -rf /Users/" & user & "/Library/Preferences/one.krass.RailDesk/RailDesk2.toml /var/root/Library/Preferences/one.krass.RailDesk/;"

  set sh5 to "launchctl load -w /Library/LaunchDaemons/one.krass.RailDesk_service.plist;"

  set sh to sh1 & sh2 & sh3 & sh4 & sh5

  do shell script sh with prompt "RailDesk wants to install daemon and agent" with administrator privileges
end run
