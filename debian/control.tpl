Source: raildesk-server
Section: net
Priority: optional
Maintainer: RailDesk <dev@raildesk.ru>
Build-Depends: debhelper (>= 10), pkg-config
Standards-Version: 4.5.0
Homepage: https://raildesk.ru/

Package: raildesk-server-hbbs
Architecture: {{ ARCH }}
Depends: systemd ${misc:Depends}
Description: RailDesk server
 Self-host your own RailDesk server.

Package: raildesk-server-hbbr
Architecture: {{ ARCH }}
Depends: systemd ${misc:Depends}
Description: RailDesk server
 Self-host your own RailDesk server.
 This package contains the RailDesk relay server.

Package: raildesk-server-utils
Architecture: {{ ARCH }}
Depends: ${misc:Depends}
Description: RailDesk server
 Self-host your own RailDesk server.
 This package contains the RailDesk utility binaries.
