//! Live engine adapter.
//!
//! Discovery and torrent creation are real. The transfer layer is still a stub,
//! so transfer commands are rejected and the Transfers screen says so
//! explicitly.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::{
    AppSettings, DiscoveryState, Engine, EngineCommand, EngineMode, EngineSnapshot, PeerSnapshot,
    PieceState, ShareSnapshot, ShareStatus,
};
use crate::discovery::{DiscoverySession, SERVICE_TYPE, local_ipv4};
use crate::torrent::{TorrentClient, TorrentMetadata};
use crate::torrent_utils::verify_torrent_hashes;

const DISCOVERY_RETRY: Duration = Duration::from_secs(5);
const DISCOVERY_POLL: Duration = Duration::from_millis(500);
const DEFAULT_PIECE_LENGTH: u32 = 262_144;

struct LiveShare {
    snapshot: ShareSnapshot,
    metadata: Option<TorrentMetadata>,
    path: PathBuf,
}

struct LiveState {
    discovering: bool,
    discovery_error: Option<String>,
    peers: Vec<PeerSnapshot>,
    last_scan: Option<Instant>,
    shares: Vec<LiveShare>,
    next_share_id: u64,
    settings: AppSettings,
    settings_revision: u64,
}

pub struct LiveEngine {
    sender: watch::Sender<Arc<EngineSnapshot>>,
    /// Kept alive so `send` never sees a closed channel.
    _receiver: watch::Receiver<Arc<EngineSnapshot>>,
    state: Arc<Mutex<LiveState>>,
    peer_id: String,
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
        let default_instance = format!("{host}-{suffix}");

        let mut settings = load_settings().unwrap_or_default();
        if settings.instance_name.is_empty() {
            settings.instance_name = default_instance.clone();
        }
        settings = settings.normalized();

        let state = Arc::new(Mutex::new(LiveState {
            discovering: false,
            discovery_error: None,
            peers: Vec::new(),
            last_scan: None,
            shares: Vec::new(),
            next_share_id: 1,
            settings,
            settings_revision: 0,
        }));

        let initial = {
            let state = state.lock().expect("live state poisoned");
            build_snapshot(&state, &peer_id)
        };
        let (sender, receiver) = watch::channel(Arc::new(initial));
        let stop = Arc::new(AtomicBool::new(false));

        let thread_state = Arc::clone(&state);
        let thread_sender = sender.clone();
        let thread_stop = Arc::clone(&stop);
        let thread_peer_id = peer_id.clone();
        thread::Builder::new()
            .name("kabagi-discovery".to_string())
            .spawn(move || {
                let mut session: Option<DiscoverySession> = None;
                let mut last_attempt: Option<Instant> = None;
                let mut session_revision: Option<u64> = None;
                let fallback_instance = default_instance;

                loop {
                    if thread_stop.load(Ordering::Relaxed) {
                        break;
                    }

                    let (enabled, port, instance_name, revision) = {
                        let state = thread_state.lock().expect("live state poisoned");
                        (
                            state.settings.discovery_enabled,
                            state.settings.listen_port,
                            if state.settings.instance_name.is_empty() {
                                fallback_instance.clone()
                            } else {
                                state.settings.instance_name.clone()
                            },
                            state.settings_revision,
                        )
                    };

                    if !enabled {
                        if session.is_some() || session_revision.is_some() {
                            session = None;
                            session_revision = None;
                            let mut state = thread_state.lock().expect("live state poisoned");
                            state.discovering = false;
                            state.discovery_error = None;
                            state.peers.clear();
                            drop(state);
                            publish(&thread_sender, &thread_state, &thread_peer_id);
                        }
                        thread::sleep(Duration::from_millis(250));
                        continue;
                    }

                    let revision_changed = session_revision != Some(revision);
                    let retry_due = last_attempt
                        .map(|attempt| attempt.elapsed() >= DISCOVERY_RETRY)
                        .unwrap_or(true);
                    if revision_changed || (session.is_none() && retry_due) {
                        last_attempt = Some(Instant::now());
                        session = None;
                        let mut properties = HashMap::new();
                        properties.insert("peer_id".to_string(), thread_peer_id.clone());
                        properties.insert("version".to_string(), "0.1".to_string());
                        properties.insert("service".to_string(), "kabagi".to_string());
                        match DiscoverySession::start(&instance_name, port, properties) {
                            Ok(started) => {
                                tracing::info!(
                                    "mDNS discovery started for {} on port {}",
                                    instance_name,
                                    port
                                );
                                session = Some(started);
                                session_revision = Some(revision);
                                let mut state = thread_state.lock().expect("live state poisoned");
                                state.discovering = true;
                                state.discovery_error = None;
                                state.last_scan = Some(Instant::now());
                                drop(state);
                                publish(&thread_sender, &thread_state, &thread_peer_id);
                            }
                            Err(error) => {
                                tracing::warn!("mDNS discovery failed: {error}");
                                session_revision = Some(revision);
                                let mut state = thread_state.lock().expect("live state poisoned");
                                state.discovering = false;
                                state.discovery_error = Some(error.to_string());
                                drop(state);
                                publish(&thread_sender, &thread_state, &thread_peer_id);
                            }
                        }
                    }

                    if let Some(session) = session.as_mut() {
                        let peers = session
                            .poll(DISCOVERY_POLL)
                            .into_iter()
                            .map(|peer| PeerSnapshot {
                                id: peer.fullname.clone(),
                                name: peer.name.clone(),
                                address: peer.address.to_string(),
                                port: peer.port,
                                share: peer.get_property("torrent_name"),
                                version: peer.get_property("version"),
                                online: peer.is_online(),
                            })
                            .collect::<Vec<_>>();

                        let mut state = thread_state.lock().expect("live state poisoned");
                        state.peers = peers;
                        state.discovering = true;
                        state.discovery_error = None;
                        state.last_scan = Some(Instant::now());
                        drop(state);
                        publish(&thread_sender, &thread_state, &thread_peer_id);
                    } else {
                        thread::sleep(Duration::from_millis(250));
                    }
                }
            })
            .ok();

        Self {
            sender,
            _receiver: receiver,
            state,
            peer_id,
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
            EngineCommand::CreateShare(path) => self.create_share(path),
            EngineCommand::RemoveShare(id) => {
                let mut state = self.state.lock().expect("live state poisoned");
                state.shares.retain(|share| share.snapshot.id != id);
                drop(state);
                publish(&self.sender, &self.state, &self.peer_id);
            }
            EngineCommand::VerifyShare(id) => self.verify_share(id),
            EngineCommand::RefreshDiscovery => {
                // Browsing is continuous; the next poll refreshes `last_scan`.
                tracing::info!("discovery refresh requested");
            }
            EngineCommand::UpdateSettings(settings) => {
                let settings = settings.normalized();
                let mut state = self.state.lock().expect("live state poisoned");
                state.settings = settings.clone();
                state.settings_revision += 1;
                drop(state);
                save_settings(&settings);
                publish(&self.sender, &self.state, &self.peer_id);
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

impl LiveEngine {
    fn create_share(&self, path: PathBuf) {
        let (id, path) = {
            let mut state = self.state.lock().expect("live state poisoned");
            let id = state.next_share_id;
            state.next_share_id += 1;
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "share".to_string());
            let path = std::fs::canonicalize(&path).unwrap_or(path);
            state.shares.push(LiveShare {
                snapshot: ShareSnapshot {
                    id,
                    name,
                    path: path.to_string_lossy().to_string(),
                    total_bytes: 0,
                    piece_length: DEFAULT_PIECE_LENGTH,
                    pieces: Arc::from(Vec::new()),
                    file_count: 0,
                    folder_count: 0,
                    status: ShareStatus::Hashing,
                    notice: Some("Hashing files…".to_string()),
                    error: None,
                },
                metadata: None,
                path: path.clone(),
            });
            drop(state);
            publish(&self.sender, &self.state, &self.peer_id);
            (id, path)
        };

        let state = Arc::clone(&self.state);
        let sender = self.sender.clone();
        let peer_id = self.peer_id.clone();
        thread::Builder::new()
            .name("kabagi-hash".to_string())
            .spawn(move || {
                let result = create_metadata(&path);
                let mut guard = state.lock().expect("live state poisoned");
                if let Some(share) = guard
                    .shares
                    .iter_mut()
                    .find(|share| share.snapshot.id == id)
                {
                    match result {
                        Ok(metadata) => {
                            let folders: HashSet<_> = metadata
                                .files
                                .iter()
                                .filter_map(|file| file.path.parent())
                                .filter(|parent| !parent.as_os_str().is_empty())
                                .collect();
                            share.snapshot.total_bytes = metadata.size;
                            share.snapshot.piece_length = metadata.piece_length;
                            share.snapshot.pieces =
                                vec![PieceState::Have; metadata.pieces.len()].into();
                            share.snapshot.file_count = metadata.files.len();
                            share.snapshot.folder_count = folders.len();
                            share.snapshot.status = ShareStatus::Ready;
                            share.snapshot.notice = Some(
                                "Metadata ready. Piece serving is not implemented yet.".to_string(),
                            );
                            share.snapshot.error = None;
                            share.metadata = Some(metadata);
                        }
                        Err(error) => {
                            share.snapshot.status = ShareStatus::Failed;
                            share.snapshot.notice = None;
                            share.snapshot.error = Some(error);
                        }
                    }
                }
                drop(guard);
                publish(&sender, &state, &peer_id);
            })
            .ok();
    }

    fn verify_share(&self, id: u64) {
        let job = {
            let mut state = self.state.lock().expect("live state poisoned");
            let Some(share) = state
                .shares
                .iter_mut()
                .find(|share| share.snapshot.id == id)
            else {
                return;
            };
            if matches!(
                share.snapshot.status,
                ShareStatus::Hashing | ShareStatus::Verifying
            ) {
                return;
            }
            let Some(metadata) = share.metadata.clone() else {
                share.snapshot.status = ShareStatus::Failed;
                share.snapshot.error = Some("No torrent metadata is available".to_string());
                drop(state);
                publish(&self.sender, &self.state, &self.peer_id);
                return;
            };
            share.snapshot.status = ShareStatus::Verifying;
            share.snapshot.notice = None;
            share.snapshot.error = None;
            let path = share.path.clone();
            drop(state);
            publish(&self.sender, &self.state, &self.peer_id);
            (metadata, path)
        };

        let (metadata, path) = job;
        let state = Arc::clone(&self.state);
        let sender = self.sender.clone();
        let peer_id = self.peer_id.clone();
        thread::Builder::new()
            .name("kabagi-verify".to_string())
            .spawn(move || {
                let result = verify_torrent_hashes(&metadata, &path);
                let mut guard = state.lock().expect("live state poisoned");
                if let Some(share) = guard
                    .shares
                    .iter_mut()
                    .find(|share| share.snapshot.id == id)
                {
                    match result {
                        Ok(()) => {
                            share.snapshot.status = ShareStatus::Ready;
                            share.snapshot.notice = Some("All pieces verified.".to_string());
                            share.snapshot.error = None;
                        }
                        Err(error) => {
                            share.snapshot.status = ShareStatus::Invalid;
                            share.snapshot.notice = None;
                            share.snapshot.error = Some(error);
                        }
                    }
                }
                drop(guard);
                publish(&sender, &state, &peer_id);
            })
            .ok();
    }
}

fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("kabagi").join("settings.json"))
}

fn load_settings() -> Option<AppSettings> {
    let path = config_path()?;
    let contents = fs::read_to_string(path).ok()?;
    serde_json::from_str(&contents).ok()
}

fn save_settings(settings: &AppSettings) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        tracing::warn!("cannot create config directory: {error}");
        return;
    }
    match serde_json::to_string_pretty(settings) {
        Ok(json) => {
            if let Err(error) = fs::write(&path, json) {
                tracing::warn!("cannot save settings to {path:?}: {error}");
            }
        }
        Err(error) => tracing::warn!("cannot serialize settings: {error}"),
    }
}

fn create_metadata(path: &Path) -> Result<TorrentMetadata, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("cannot start hashing runtime: {error}"))?;
    let client = TorrentClient::new(6881);
    runtime
        .block_on(client.create_torrent(path, DEFAULT_PIECE_LENGTH))
        .map_err(|error| error.to_string())
}

fn publish(
    sender: &watch::Sender<Arc<EngineSnapshot>>,
    state: &Arc<Mutex<LiveState>>,
    peer_id: &str,
) {
    let snapshot = {
        let state = state.lock().expect("live state poisoned");
        build_snapshot(&state, peer_id)
    };
    let _ = sender.send(Arc::new(snapshot));
}

fn build_snapshot(state: &LiveState, peer_id: &str) -> EngineSnapshot {
    let mut snapshot = EngineSnapshot::empty(EngineMode::Live);
    snapshot.discovery = DiscoveryState {
        discovering: state.discovering,
        peer_id: peer_id.to_string(),
        interface: local_ipv4()
            .map(|address| address.to_string())
            .unwrap_or_else(|| "—".to_string()),
        service: SERVICE_TYPE.to_string(),
        peers_online: state.peers.len(),
        last_scan: state.last_scan,
        error: state.discovery_error.clone(),
    };
    snapshot.peers = state.peers.clone();
    snapshot.settings = state.settings.clone();
    snapshot.shares = state
        .shares
        .iter()
        .map(|share| share.snapshot.clone())
        .collect();
    snapshot.notice = Some(
        "The transfer engine is not implemented yet. Run with --fixture to preview the UI."
            .to_string(),
    );
    snapshot
}
