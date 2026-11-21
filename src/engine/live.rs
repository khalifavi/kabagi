//! Live engine adapter.
//!
//! Discovery is real: this publishes a `_kabagi._tcp` service and browses for
//! other instances. The transfer layer is still a stub, so transfer commands
//! are rejected and the Transfers screen says so explicitly.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::{DiscoveryState, Engine, EngineCommand, EngineMode, EngineSnapshot, PeerSnapshot};
use crate::discovery::{DiscoverySession, SERVICE_TYPE, local_ipv4};

const DISCOVERY_RETRY: Duration = Duration::from_secs(5);
const DISCOVERY_POLL: Duration = Duration::from_millis(500);

pub struct LiveEngine {
    sender: watch::Sender<Arc<EngineSnapshot>>,
    /// Kept alive so `send` never sees a closed channel.
    _receiver: watch::Receiver<Arc<EngineSnapshot>>,
    stop: Arc<AtomicBool>,
}

impl LiveEngine {
    pub fn new() -> Self {
        let suffix = uuid::Uuid::new_v4().to_string()[..4].to_lowercase();
        let peer_id = format!("KABAGI-{}", suffix.to_uppercase());
        let host = std::env::var("HOSTNAME")
            .or_else(|_| std::env::var("COMPUTERNAME"))
            .unwrap_or_else(|_| "kabagi".to_string());
        let host = host.split('.').next().unwrap_or("kabagi").to_lowercase();
        let host: String = host
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '-' {
                    ch
                } else {
                    '-'
                }
            })
            .collect();
        let host = if host.is_empty() { "kabagi" } else { &host };
        let instance = format!("{host}-{suffix}");

        let mut initial = EngineSnapshot::empty(EngineMode::Live);
        initial.discovery.peer_id = peer_id.clone();
        initial.discovery.interface = local_ipv4()
            .map(|address| address.to_string())
            .unwrap_or_else(|| "—".to_string());
        initial.notice = Some(
            "The transfer engine is not implemented yet. Run with --fixture to preview the UI."
                .to_string(),
        );

        let (sender, receiver) = watch::channel(Arc::new(initial));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_sender = sender.clone();
        let thread_stop = Arc::clone(&stop);

        thread::Builder::new()
            .name("kabagi-discovery".to_string())
            .spawn(move || {
                let mut session: Option<DiscoverySession> = None;
                let mut last_attempt: Option<Instant> = None;

                loop {
                    if thread_stop.load(Ordering::Relaxed) {
                        break;
                    }

                    let should_retry = session.is_none()
                        && last_attempt
                            .map(|attempt| attempt.elapsed() >= DISCOVERY_RETRY)
                            .unwrap_or(true);
                    if should_retry {
                        last_attempt = Some(Instant::now());
                        let mut properties = HashMap::new();
                        properties.insert("peer_id".to_string(), peer_id.clone());
                        properties.insert("version".to_string(), "0.1".to_string());
                        properties.insert("service".to_string(), "kabagi".to_string());
                        match DiscoverySession::start(&instance, 6881, properties) {
                            Ok(started) => {
                                tracing::info!("mDNS discovery started for {}", instance);
                                session = Some(started);
                            }
                            Err(error) => {
                                tracing::warn!("mDNS discovery failed: {error}");
                                let snapshot =
                                    live_snapshot(&peer_id, Vec::new(), Some(error.to_string()));
                                let _ = thread_sender.send(Arc::new(snapshot));
                            }
                        }
                    }

                    let (peers, error) = match session.as_mut() {
                        Some(session) => (session.poll(DISCOVERY_POLL), None),
                        None => (
                            Vec::new(),
                            Some("mDNS discovery is unavailable".to_string()),
                        ),
                    };

                    let snapshot = live_snapshot(&peer_id, peers, error);
                    let _ = thread_sender.send(Arc::new(snapshot));

                    if session.is_none() {
                        thread::sleep(Duration::from_millis(250));
                    }
                }
            })
            .ok();

        Self {
            sender,
            _receiver: receiver,
            stop,
        }
    }
}

impl Default for LiveEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for LiveEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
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
        match command {
            EngineCommand::RefreshDiscovery => {
                // Browsing is continuous; the next poll refreshes `last_scan`.
                tracing::info!("discovery refresh requested");
            }
            other => {
                tracing::info!(
                    ?other,
                    "ignoring engine command: transfer layer unavailable"
                );
            }
        }
    }
}

fn live_snapshot(
    peer_id: &str,
    peers: Vec<crate::discovery::DiscoveredPeer>,
    error: Option<String>,
) -> EngineSnapshot {
    let peers: Vec<PeerSnapshot> = peers
        .iter()
        .map(|peer| PeerSnapshot {
            id: peer.fullname.clone(),
            name: peer.name.clone(),
            address: peer.address.to_string(),
            port: peer.port,
            share: peer.get_property("torrent_name"),
            version: peer.get_property("version"),
            online: peer.is_online(),
        })
        .collect();

    let mut snapshot = EngineSnapshot::empty(EngineMode::Live);
    snapshot.discovery = DiscoveryState {
        discovering: error.is_none(),
        peer_id: peer_id.to_string(),
        interface: local_ipv4()
            .map(|address| address.to_string())
            .unwrap_or_else(|| "—".to_string()),
        service: SERVICE_TYPE.to_string(),
        peers_online: peers.len(),
        last_scan: Some(Instant::now()),
        error,
    };
    snapshot.peers = peers;
    snapshot.notice = Some(
        "The transfer engine is not implemented yet. Run with --fixture to preview the UI."
            .to_string(),
    );
    snapshot
}
