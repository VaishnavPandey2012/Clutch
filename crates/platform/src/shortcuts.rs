use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use std::sync::{
    Arc, Mutex, Weak,
    mpsc::{Receiver, SyncSender, sync_channel},
};

struct Listener {
    wake: Box<dyn Fn() + Send + Sync>,
    pending: SyncSender<u32>,
}

// global-hotkey installs a single process-wide callback. A weak reference lets the GUI
// and its event queue be dropped when the manager exits, including on reinitialization.
static LISTENER: Mutex<Weak<Listener>> = Mutex::new(Weak::new());

fn receive(event: GlobalHotKeyEvent) {
    if event.state != HotKeyState::Pressed {
        return;
    }
    let listener = LISTENER.lock().ok().and_then(|weak| weak.upgrade());
    if let Some(listener) = listener
        && listener.pending.try_send(event.id).is_ok()
    {
        (listener.wake)();
    }
}

/// One manager per desktop event loop. Drop on the same UI thread that created it.
pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    bindings: Vec<(HotKey, usize)>,
    _listener: Arc<Listener>,
    events: Receiver<u32>,
}

impl Hotkeys {
    pub fn new() -> Result<Self, String> {
        Self::with_waker(|| {})
    }

    /// Wake a sleeping UI on key presses without a frame timer.
    pub fn with_waker(wake: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none() {
            return Err("Global shortcuts need X11.".into());
        }
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let (pending, events) = sync_channel(16);
        let listener = Arc::new(Listener {
            wake: Box::new(wake),
            pending,
        });
        let mut slot = LISTENER
            .lock()
            .map_err(|_| "Shortcut service unavailable.")?;
        if slot.upgrade().is_some() {
            return Err("Shortcuts are already registered in this process.".into());
        }
        *slot = Arc::downgrade(&listener);
        GlobalHotKeyEvent::set_event_handler(Some(receive));
        Ok(Self {
            manager,
            bindings: vec![],
            _listener: listener,
            events,
        })
    }

    /// Each slot has its own registration. A bad key does not disable unrelated shortcuts.
    pub fn set(&mut self, shortcuts: &[String]) -> Vec<String> {
        let (desired, mut errors) = bindings(shortcuts);
        let old = std::mem::take(&mut self.bindings);
        for &(key, _) in &old {
            if !desired.iter().any(|(next, _)| key == *next)
                && let Err(e) = self.manager.unregister(key)
            {
                errors.push(format!("Cannot release {key}: {e}"));
            }
        }
        while self.events.try_recv().is_ok() {}
        for (key, slot) in desired {
            // Keep unchanged keys registered to avoid racing other applications.
            if old.iter().any(|(previous, _)| key == *previous) {
                self.bindings.push((key, slot));
                continue;
            }
            match self.manager.register(key) {
                Ok(()) => self.bindings.push((key, slot)),
                Err(e) => errors.push(format!("{} unavailable: {e}", shortcuts[slot])),
            }
        }
        errors
    }

    pub fn poll(&self) -> Option<usize> {
        self.events.try_iter().find_map(|id| {
            self.bindings
                .iter()
                .find(|(key, _)| key.id() == id)
                .map(|&(_, slot)| slot)
        })
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        for (key, _) in self.bindings.drain(..) {
            let _ = self.manager.unregister(key);
        }
    }
}

fn bindings(shortcuts: &[String]) -> (Vec<(HotKey, usize)>, Vec<String>) {
    let mut keys = Vec::new();
    let mut errors = Vec::new();
    for (slot, shortcut) in shortcuts.iter().enumerate() {
        let value = shortcut.trim();
        if value.is_empty() {
            continue;
        }
        let Ok(key) = value.parse::<HotKey>() else {
            errors.push(format!("Invalid shortcut {value}. Try Alt+Shift+L."));
            continue;
        };
        if !key
            .mods
            .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META)
        {
            errors.push(format!("{value} requires Ctrl, Alt, Option or Command."));
        } else if reserved(key) {
            errors.push(format!("{value} is a reserved shortcut."));
        } else if keys.iter().any(|(other, _)| key == *other) {
            errors.push(format!("{value} is assigned twice."));
        } else {
            keys.push((key, slot));
        }
    }
    (keys, errors)
}

fn reserved(key: HotKey) -> bool {
    use Code::*;
    matches!(key.key, Tab | Escape | Delete)
        || (key.mods == Modifiers::ALT && matches!(key.key, F4 | Space))
        || (key.mods == Modifiers::META && matches!(key.key, KeyL | KeyQ | KeyW | Space))
        || (key.mods == Modifiers::CONTROL && matches!(key.key, KeyA | KeyC | KeyV | KeyX | KeyZ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_defaults_and_remaps_without_registering_on_the_host() {
        let defaults = ["Alt+Shift+Space", "Alt+L", "Alt+M", "Alt+P"].map(String::from);
        let (keys, errors) = bindings(&defaults);
        assert!(errors.is_empty());
        assert_eq!(keys.len(), 4);
        let custom = [
            "",
            "Alt+Shift+Space",
            "Shift+Alt+Space",
            "P",
            "Ctrl+Option+M",
            "Alt+F4",
            "Alt++M",
        ]
        .map(String::from);
        let (keys, errors) = bindings(&custom);
        assert_eq!(
            keys.iter().map(|(_, slot)| *slot).collect::<Vec<_>>(),
            [1, 4]
        );
        assert_eq!(errors.len(), 4);
    }
}
