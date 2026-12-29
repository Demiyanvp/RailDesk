# RailDesk parity plan (client-only features)

Goal: AnyDesk/RustDesk-class client features, fully autonomous (LAN + own
relay/WebSocket), no proprietary server APIs, no server-side address book.

Implemented in this branch (separate commits per block):

- Block 1.1 — Selective pass-through hotkeys (`pass-through-keys` option,
  rdev-grab decision in `keyboard.rs`, Settings → Security dialog).
  Empty list = legacy behavior. Ctrl+Alt+R host takeover unaffected.
  Wayland: grab unavailable, dialog shows an explicit tip.
- Block 1.2 — "Port Forward" entry in the session tab menu, opening the
  existing tunnel window (`PortForwardPage`). Host may still reject via
  the existing `enable-tunnel` permission.
- Block 1.3 — `--portable` flag: config dir becomes `<exe>\RailDeskPortable\`
  via `RAILDESK_CONFIG_DIR` (`Config::path` override). Existing
  portable-service (UAC elevation on Windows) is reused as-is.
- Block 2 — "Nearby (LAN)" section on the home page fed by the existing
  FFI (`mainGetLanPeers`/`mainDiscover`/`mainRemoveDiscovered`) with
  Connect / WOL (`mainWol` → `lan::send_wol`) / Remove actions.
  Discovery itself is the existing UDP broadcast listener (port 21119).

Already present in the RustDesk base — no code needed, verified by audit:

- 3.6 File manager: two-panel session window (`file_manager_page.dart`).
- 3.7 Clipboard: text/RTF/HTML/images (ImagePng/ImageRgba/ImageSvg) and
  file URLs (`clipboard.rs`, FUSE on Linux) over the session.
- 3.8 Remote printing: Settings → Printer tab, `enable-remote-printer`
  option, Windows virtual driver install flow, print jobs via `fs`.
- 4.10 Recent sessions: PeerModel recent peers on the home page;
  favorites/address book are local (no server API).
- 4.11 Displays: toolbar display menu + follow-remote-cursor/window options.
- 4.12 Ghost cursor: multi-monitor placement via per-display rects;
  macOS Retina scaling fixed in 1.4.2. Verify on live multi-monitor hosts.

Deferred (needs a separate iteration, not a stub):

- 3.9 Gamepad forwarding: operator capture is easy (gilrs), but the host
  side needs a virtual gamepad device (ViGEm on Windows, uinput on Linux).
  Adding a dead flag/UI would be dishonest; implement end-to-end later.

Performance notes: hotkey decision is O(1) (parsed-list cache keyed by the
raw option, press-decision cache for matching releases, fast path when the
list is empty). LAN list refresh parses JSON only when the payload changed.
No new protocol messages were added; LAN mode and host takeover untouched.
