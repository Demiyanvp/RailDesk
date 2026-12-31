//! Host-side dynamic input takeover.
//!
//! The host user can reclaim control locally: while a peer holds the
//! keyboard/mouse permission, physical input on the host machine
//! (mouse movement, mouse buttons, wheel or key presses which are not
//! the synthetic input injected for the peer) revokes the peer's
//! effective keyboard permission until the host gives control back.
//! Control can be given back / taken over manually with the global
//! hotkey `Ctrl+Alt+R` on the host, or with the permission switches in
//! the connection manager window.
//!
//! This module owns:
//! - a registry of per-connection control channels,
//! - a short-lived record of recently injected (synthetic) input so the
//!   local watcher can tell injected events apart from real ones,
//! - (desktop only) a low level `rdev` listener thread reporting real
//!   local input activity.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hbb_common::log;
use hbb_common::tokio::sync::mpsc;

/// Events delivered to a `Connection` loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostControlEvent {
    /// Real local input was detected on the host machine.
    LocalInput,
    /// The host hotkey (Ctrl+Alt+R) was pressed locally.
    ToggleControl,
}

lazy_static::lazy_static! {
    static ref SUBSCRIBERS: Mutex<HashMap<i32, mpsc::UnboundedSender<HostControlEvent>>> =
        Mutex::new(HashMap::new());
}

/// Register a connection so it receives local-input notifications.
pub fn register(conn_id: i32, tx: mpsc::UnboundedSender<HostControlEvent>) {
    SUBSCRIBERS.lock().unwrap().insert(conn_id, tx);
}

/// Remove a connection from the registry.
pub fn unregister(conn_id: i32) {
    SUBSCRIBERS.lock().unwrap().remove(&conn_id);
}

fn notify(event: HostControlEvent) {
    let txs: Vec<mpsc::UnboundedSender<HostControlEvent>> =
        SUBSCRIBERS.lock().unwrap().values().cloned().collect();
    for tx in txs {
        let _ = tx.send(event);
    }
}

/// Notify all connections that real local input happened on the host.
pub fn notify_local_input() {
    notify(HostControlEvent::LocalInput);
}

/// Notify all connections to toggle who holds control.
pub fn notify_toggle_control() {
    notify(HostControlEvent::ToggleControl);
}

// ---------------------------------------------------------------------------
// Synthetic (peer-injected) input record.
//
// Injected events are also visible to OS level hooks/listeners, so the
// watcher needs a short memory of what we injected ourselves in order
// to ignore it. Windows/macOS injection tags events with
// `ENIGO_INPUT_EXTRA_VALUE`, but that tag is not exposed through the
// `rdev` listener API, hence the time correlation below.
// ---------------------------------------------------------------------------

#[derive(Default)]
struct SyntheticState {
    // Short history of injected mouse moves. A single slot races with
    // rapid pans: by the time the OS hook reports an injected move, the
    // slot may already hold a newer position, and the move is then
    // misclassified as local input (false control reclaim).
    recent_mouse_moves: VecDeque<(Instant, i32, i32)>,
    // Position (recorded coordinates) of the newest injected move the
    // OS hook has already explained. Base point for delta matching;
    // reset whenever the history drains (gap between drags).
    last_consumed: Option<(i32, i32)>,
    last_mouse_button: Option<Instant>,
    last_wheel: Option<Instant>,
    last_key: Option<Instant>,
}

lazy_static::lazy_static! {
    static ref SYNTHETIC: Mutex<SyntheticState> = Mutex::new(SyntheticState::default());
}

pub fn record_synthetic_mouse_move(x: i32, y: i32) {
    let mut state = SYNTHETIC.lock().unwrap();
    // Prune first: a history holding only stale entries belongs to a
    // finished burst, so its consumed base must not leak into this one.
    while state
        .recent_mouse_moves
        .front()
        .map(|(t, _, _)| t.elapsed() >= Duration::from_millis(300))
        .unwrap_or(false)
    {
        state.recent_mouse_moves.pop_front();
    }
    if state.recent_mouse_moves.is_empty() {
        state.last_consumed = None;
    }
    let now = Instant::now();
    state.recent_mouse_moves.push_back((now, x, y));
    while state
        .recent_mouse_moves
        .front()
        .map(|(t, _, _)| t.elapsed() >= Duration::from_millis(300))
        .unwrap_or(false)
    {
        state.recent_mouse_moves.pop_front();
    }
    while state.recent_mouse_moves.len() > 128 {
        state.recent_mouse_moves.pop_front();
    }
}

pub fn record_synthetic_mouse_button() {
    SYNTHETIC.lock().unwrap().last_mouse_button = Some(Instant::now());
}

pub fn record_synthetic_wheel() {
    SYNTHETIC.lock().unwrap().last_wheel = Some(Instant::now());
}

pub fn record_synthetic_key() {
    SYNTHETIC.lock().unwrap().last_key = Some(Instant::now());
}

fn synthetic_mouse_move_near(x: f64, y: f64, last_hook: Option<(f64, f64)>) -> bool {
    let mut lock = SYNTHETIC.lock().unwrap();
    while lock
        .recent_mouse_moves
        .front()
        .map(|(t, _, _)| t.elapsed() >= Duration::from_millis(300))
        .unwrap_or(false)
    {
        lock.recent_mouse_moves.pop_front();
    }
    if lock.recent_mouse_moves.is_empty() {
        lock.last_consumed = None;
        return false;
    }
    // 1) Exact position match (works when hook and recorded coordinates
    //    share a space). Consume everything up to the matched record:
    //    older records were necessarily reported by earlier hook events.
    if let Some(idx) = lock.recent_mouse_moves.iter().position(|(_, sx, sy)| {
        let dx = x - *sx as f64;
        let dy = y - *sy as f64;
        dx * dx + dy * dy <= 64.0
    }) {
        let (mx, my) = (lock.recent_mouse_moves[idx].1, lock.recent_mouse_moves[idx].2);
        for _ in 0..=idx {
            lock.recent_mouse_moves.pop_front();
        }
        lock.last_consumed = Some((mx, my));
        return true;
    }
    // 2) Delta match: under display scaling / DPI virtualization the
    //    recorded and hook coordinates differ by a linear transform, so
    //    absolute positions diverge but movement direction is preserved.
    //    Compare the hook delta since the previous hook event with the
    //    injected delta since the last consumed record. Records are
    //    taken before injection, so this hook event may correspond to
    //    any prefix of the pending history (the hook can coalesce or
    //    lag behind); try prefixes newest-first. A pure time window
    //    must NOT be used here: while the operator drags continuously,
    //    records arrive every few ms and any host move would fall
    //    inside it, silently disabling move-based reclaim.
    if let Some((lx, ly)) = last_hook {
        let (hx, hy) = (x - lx, y - ly);
        let hlen2 = hx * hx + hy * hy;
        if hlen2 >= 4.0 {
            let (bx, by) = match lock.last_consumed {
                Some(b) => (b.0 as f64, b.1 as f64),
                None => {
                    let f = lock.recent_mouse_moves.front().unwrap();
                    (f.1 as f64, f.2 as f64)
                }
            };
            let mut matched: Option<usize> = None;
            for i in (0..lock.recent_mouse_moves.len()).rev() {
                let r = lock.recent_mouse_moves[i];
                let (cx, cy) = (r.1 as f64 - bx, r.2 as f64 - by);
                let clen2 = cx * cx + cy * cy;
                if clen2 < 4.0 {
                    continue;
                }
                let cos = (hx * cx + hy * cy) / (hlen2.sqrt() * clen2.sqrt());
                let ratio = hlen2.sqrt() / clen2.sqrt();
                if cos > 0.85 && ratio > 0.25 && ratio < 3.0 {
                    matched = Some(i);
                    break;
                }
            }
            if let Some(i) = matched {
                let (mx, my) = (lock.recent_mouse_moves[i].1, lock.recent_mouse_moves[i].2);
                for _ in 0..=i {
                    lock.recent_mouse_moves.pop_front();
                }
                lock.last_consumed = Some((mx, my));
                return true;
            }
        }
    }
    // 3) Burst start: no hook event has explained any record of this
    //    burst yet, so there is no delta base. The hook reports an
    //    injected move within a few ms, so a very fresh record with no
    //    consumed base is synthetic. (A host move landing exactly in
    //    this tiny window is ignored once; delta matching takes over
    //    immediately after, so reclaim still fires within a few moves.)
    if lock.last_consumed.is_none() {
        if let Some((t, sx, sy)) = lock.recent_mouse_moves.back() {
            if t.elapsed() < Duration::from_millis(40) {
                let (nx, ny) = (*sx, *sy);
                let n = lock.recent_mouse_moves.len();
                for _ in 0..n {
                    lock.recent_mouse_moves.pop_front();
                }
                lock.last_consumed = Some((nx, ny));
                return true;
            }
        }
    }
    false
}

fn synthetic_recent(which: SyntheticKind) -> bool {
    let lock = SYNTHETIC.lock().unwrap();
    let (time, window) = match which {
        SyntheticKind::Button => (lock.last_mouse_button, Duration::from_millis(150)),
        SyntheticKind::Wheel => (lock.last_wheel, Duration::from_millis(150)),
        SyntheticKind::Key => (lock.last_key, Duration::from_millis(80)),
    };
    match time {
        Some(t) => t.elapsed() < window,
        None => false,
    }
}

#[derive(Clone, Copy)]
enum SyntheticKind {
    Button,
    Wheel,
    Key,
}

// ---------------------------------------------------------------------------
// Local input watcher (desktop only).
// ---------------------------------------------------------------------------

static WATCHER_RUNNING: AtomicBool = AtomicBool::new(false);

/// Start the local input watcher once. No-op on mobile platforms and on
/// setups where `rdev::listen` is unavailable (e.g. Wayland).
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub fn ensure_started() {
    if WATCHER_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        use rdev::{EventType, Key as RdevKey};

        let mut pressed: HashSet<RdevKey> = HashSet::new();
        let mut last_local_mouse: Option<(f64, f64)> = None;
        let mut last_hook_mouse: Option<(f64, f64)> = None;
        let mut last_notify = Instant::now() - Duration::from_secs(1);

        let mut notify_throttled = |last_notify: &mut Instant, window: Duration| {
            if last_notify.elapsed() >= window {
                *last_notify = Instant::now();
                true
            } else {
                false
            }
        };

        let result = rdev::listen(move |event| match event.event_type {
            EventType::MouseMove { x, y } => {
                let prev_hook_mouse = last_hook_mouse.replace((x, y));
                if synthetic_mouse_move_near(x, y, prev_hook_mouse) {
                    return;
                }
                if let Some((lx, ly)) = last_local_mouse {
                    let dx = x - lx;
                    let dy = y - ly;
                    if dx * dx + dy * dy < 4.0 {
                        return;
                    }
                }
                last_local_mouse = Some((x, y));
                if notify_throttled(&mut last_notify, Duration::from_millis(300)) {
                    notify_local_input();
                }
            }
            EventType::ButtonPress(_) | EventType::ButtonRelease(_) => {
                if synthetic_recent(SyntheticKind::Button) {
                    return;
                }
                if notify_throttled(&mut last_notify, Duration::from_millis(300)) {
                    notify_local_input();
                }
            }
            EventType::Wheel { .. } => {
                if synthetic_recent(SyntheticKind::Wheel) {
                    return;
                }
                if notify_throttled(&mut last_notify, Duration::from_millis(300)) {
                    notify_local_input();
                }
            }
            EventType::KeyPress(key) => {
                pressed.insert(key);
                let ctrl = pressed.contains(&RdevKey::ControlLeft)
                    || pressed.contains(&RdevKey::ControlRight);
                let alt = pressed.contains(&RdevKey::Alt)
                    || pressed.contains(&RdevKey::AltGr);
                if ctrl && alt && key == RdevKey::KeyR {
                    if !synthetic_recent(SyntheticKind::Key) {
                        notify_toggle_control();
                    }
                    return;
                }
                if synthetic_recent(SyntheticKind::Key) {
                    return;
                }
                if notify_throttled(&mut last_notify, Duration::from_millis(300)) {
                    notify_local_input();
                }
            }
            EventType::KeyRelease(key) => {
                pressed.remove(&key);
            }
        });
        WATCHER_RUNNING.store(false, Ordering::SeqCst);
        if let Err(err) = result {
            log::warn!(
                "Local input watcher unavailable (host takeover by local input disabled): {err:?}"
            );
        }
    });
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn ensure_started() {}
