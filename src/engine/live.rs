//! Live engine adapter.
//!
//! The current core can create torrents, discover services, and verify files,
//! but it cannot yet move pieces between peers. Rather than inventing progress
//! numbers, the live engine publishes an empty snapshot with a clear notice and
//! rejects transfer commands. Wire the real core in here as the transfer layer
//! lands.

use super::{Engine, EngineCommand, EngineMode, EngineSnapshot};
use std::sync::Arc;
use tokio::sync::watch;

pub struct LiveEngine {
    sender: watch::Sender<Arc<EngineSnapshot>>,
}

impl LiveEngine {
    pub fn new() -> Self {
        let mut snapshot = EngineSnapshot::empty(EngineMode::Live);
        snapshot.notice = Some(
            "The transfer engine is not implemented yet. Run with --fixture to preview the UI."
                .to_string(),
        );
        let (sender, _receiver) = watch::channel(Arc::new(snapshot));
        Self { sender }
    }
}

impl Default for LiveEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine for LiveEngine {
    fn snapshot(&self) -> Arc<EngineSnapshot> {
        self.sender.borrow().clone()
    }

    fn subscribe(&self) -> watch::Receiver<Arc<EngineSnapshot>> {
        self.sender.subscribe()
    }

    fn dispatch(&self, command: EngineCommand) {
        tracing::info!(
            ?command,
            "ignoring engine command: transfer layer unavailable"
        );
    }
}
