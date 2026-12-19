//! Terminal mouse-capture cleanup that must run on every exit path.
//!
//! Normal shutdown calls `TuiAltScreen::stop`, but panics and SIGINT/SIGTERM
//! can bypass that path. A process-global weak handle lets the panic hook, the
//! signal listener, and the RAII guard all force the mouse-reset sequence.

use std::sync::{Arc, Mutex, OnceLock, Weak};

use rpi_tui::TuiAltScreen;

static ACTIVE: OnceLock<Mutex<Option<Weak<TuiAltScreen>>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<Weak<TuiAltScreen>>> {
    ACTIVE.get_or_init(|| Mutex::new(None))
}

/// Write the mouse-off sequence for the active TUI, if one is registered.
pub(crate) fn disable_active_mouse() {
    let active = slot()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    if let Some(tui) = active.and_then(|weak| weak.upgrade()) {
        tui.disable_mouse_capture();
    }
}

/// RAII guard: disables mouse capture when dropped (normal exit or unwind).
pub(crate) struct TerminalGuard {
    tui: Weak<TuiAltScreen>,
}

impl TerminalGuard {
    pub(crate) fn install(tui: &Arc<TuiAltScreen>) -> Self {
        *slot()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::downgrade(tui));
        install_panic_hook();
        Self {
            tui: Arc::downgrade(tui),
        }
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if let Some(tui) = self.tui.upgrade() {
            tui.disable_mouse_capture();
            let mut active = slot()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if active
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|current| Arc::as_ptr(&current) == Arc::as_ptr(&tui))
            {
                *active = None;
            }
        }
    }
}

fn install_panic_hook() {
    static HOOK: OnceLock<()> = OnceLock::new();
    HOOK.get_or_init(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            disable_active_mouse();
            previous(info);
        }));
    });
}

/// Wait for a termination signal (SIGINT/SIGTERM on Unix, Ctrl-C elsewhere).
pub(crate) async fn wait_for_termination_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigint = signal(SignalKind::interrupt()).ok();
        let mut sigterm = signal(SignalKind::terminate()).ok();
        let wait_int = async {
            match sigint.as_mut() {
                Some(stream) => {
                    stream.recv().await;
                }
                None => std::future::pending::<()>().await,
            }
        };
        let wait_term = async {
            match sigterm.as_mut() {
                Some(stream) => {
                    stream.recv().await;
                }
                None => std::future::pending::<()>().await,
            }
        };
        tokio::select! {
            _ = wait_int => {}
            _ = wait_term => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
