//! Engine boundary between the UI and the transfer core.
//!
//! The GPUI layer never touches Tokio, mDNS, or sockets directly. It reads an
//! immutable [`EngineSnapshot`] and sends [`EngineCommand`]s back. This keeps
//! rendering cheap and makes the UI testable with a deterministic fixture.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

pub mod fixture;
pub mod live;

pub use fixture::FixtureEngine;
pub use live::LiveEngine;

/// Stable identifier for a transfer row.
pub type TransferId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineMode {
    /// Real core process. Some capabilities are still unimplemented.
    Live,
    /// Deterministic development data, enabled only with `--fixture`.
    Fixture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Download,
    Upload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferStatus {
    Queued,
    Active,
    Paused,
    Complete,
    Failed,
    /// The core exists but cannot provide this capability yet.
    Unavailable,
}

impl TransferStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Active => "Active",
            Self::Paused => "Paused",
            Self::Complete => "Complete",
            Self::Failed => "Failed",
            Self::Unavailable => "Unavailable",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::Active)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceState {
    Missing,
    InFlight,
    Have,
    Verifying,
    Invalid,
}

#[derive(Debug, Clone)]
pub struct PeerProgress {
    pub name: String,
    pub address: String,
    /// 0.0..=1.0 share of the torrent this peer has.
    pub progress: f32,
    pub rate_down: u64,
    pub rate_up: u64,
}

#[derive(Debug, Clone)]
pub struct DiscoveryState {
    pub discovering: bool,
    pub peer_id: String,
    pub interface: String,
    pub service: String,
    pub peers_online: usize,
    pub last_scan: Option<std::time::Instant>,
    pub error: Option<String>,
}

/// A peer advertised over mDNS.
#[derive(Debug, Clone)]
pub struct PeerSnapshot {
    pub id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub share: Option<String>,
    pub version: Option<String>,
    pub online: bool,
}

#[derive(Debug, Clone)]
pub struct TransferSnapshot {
    pub id: TransferId,
    pub name: String,
    pub direction: Direction,
    pub status: TransferStatus,
    pub total_bytes: u64,
    pub completed_bytes: u64,
    pub uploaded_bytes: u64,
    pub piece_length: u32,
    /// One byte per piece. Wrapped in an `Arc` so the render path never copies it.
    pub pieces: Arc<[PieceState]>,
    pub peers: Vec<PeerProgress>,
    pub file_count: usize,
    pub folder_count: usize,
    pub rate_down: u64,
    pub rate_up: u64,
    pub eta: Option<Duration>,
    pub source: String,
    pub error: Option<String>,
}

impl TransferSnapshot {
    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    pub fn have_count(&self) -> usize {
        self.pieces
            .iter()
            .filter(|piece| **piece == PieceState::Have)
            .count()
    }

    pub fn inflight_count(&self) -> usize {
        self.pieces
            .iter()
            .filter(|piece| **piece == PieceState::InFlight)
            .count()
    }

    pub fn percent(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        (self.completed_bytes as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
    }

    pub fn is_seeding(&self) -> bool {
        self.direction == Direction::Upload
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TransferTotals {
    pub rate_down: u64,
    pub rate_up: u64,
    pub active: usize,
    pub peers: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareStatus {
    Hashing,
    Ready,
    Verifying,
    Invalid,
    Failed,
}

impl ShareStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Hashing => "Hashing",
            Self::Ready => "Ready",
            Self::Verifying => "Verifying",
            Self::Invalid => "Invalid",
            Self::Failed => "Failed",
        }
    }
}

/// A torrent prepared from a local folder or file.
#[derive(Debug, Clone)]
pub struct ShareSnapshot {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub total_bytes: u64,
    pub piece_length: u32,
    pub pieces: Arc<[PieceState]>,
    pub file_count: usize,
    pub folder_count: usize,
    pub status: ShareStatus,
    pub notice: Option<String>,
    pub error: Option<String>,
}

impl ShareSnapshot {
    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    pub fn have_count(&self) -> usize {
        self.pieces
            .iter()
            .filter(|piece| **piece == PieceState::Have)
            .count()
    }

    pub fn percent(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        (self.have_count() as f32 / self.piece_count().max(1) as f32).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSettings {
    pub listen_port: u16,
    pub discovery_enabled: bool,
    pub instance_name: String,
    pub max_download: u64,
    pub max_upload: u64,
    pub verify_after_download: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            listen_port: 6881,
            discovery_enabled: true,
            instance_name: String::new(),
            max_download: 0,
            max_upload: 0,
            verify_after_download: true,
        }
    }
}

impl AppSettings {
    pub fn normalized(mut self) -> Self {
        self.listen_port = self.listen_port.clamp(1024, 65_535);
        self.instance_name = self.instance_name.trim().to_string();
        self
    }
}

#[derive(Debug, Clone)]
pub struct EngineSnapshot {
    pub mode: EngineMode,
    pub discovery: DiscoveryState,
    pub peers: Vec<PeerSnapshot>,
    pub transfers: Vec<TransferSnapshot>,
    pub totals: TransferTotals,
    pub shares: Vec<ShareSnapshot>,
    pub settings: AppSettings,
    /// Human-readable limitation shown as a banner. Never used to fake data.
    pub notice: Option<String>,
}

impl EngineSnapshot {
    pub fn empty(mode: EngineMode) -> Self {
        Self {
            mode,
            discovery: DiscoveryState {
                discovering: false,
                peer_id: "KABAGI-LOCAL".to_string(),
                interface: "—".to_string(),
                service: "_kabagi._tcp".to_string(),
                peers_online: 0,
                last_scan: None,
                error: None,
            },
            peers: Vec::new(),
            transfers: Vec::new(),
            totals: TransferTotals::default(),
            shares: Vec::new(),
            settings: AppSettings::default(),
            notice: None,
        }
    }

    pub fn recompute_totals(&mut self) {
        self.totals = totals_for(&self.transfers);
    }

    /// Transfers with actions currently available.
    pub fn selected(&self, id: Option<TransferId>) -> Option<&TransferSnapshot> {
        let id = id?;
        self.transfers.iter().find(|transfer| transfer.id == id)
    }
}

pub fn totals_for(transfers: &[TransferSnapshot]) -> TransferTotals {
    let mut totals = TransferTotals::default();
    for transfer in transfers {
        totals.rate_down += transfer.rate_down;
        totals.rate_up += transfer.rate_up;
        if transfer.status.is_active() {
            totals.active += 1;
        }
        totals.peers += transfer.peers.len();
    }
    totals
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineCommand {
    Pause(TransferId),
    Resume(TransferId),
    Cancel(TransferId),
    PauseAll,
    ResumeAll,
    Verify(TransferId),
    RefreshDiscovery,
    CreateShare(PathBuf),
    RemoveShare(u64),
    VerifyShare(u64),
    UpdateSettings(AppSettings),
}

/// Snapshot-based interface consumed by the UI.
pub trait Engine: Send + Sync {
    fn snapshot(&self) -> Arc<EngineSnapshot>;
    fn subscribe(&self) -> watch::Receiver<Arc<EngineSnapshot>>;
    fn dispatch(&self, command: EngineCommand);
}

pub fn create(fixture: bool) -> Arc<dyn Engine> {
    if fixture {
        Arc::new(FixtureEngine::new())
    } else {
        Arc::new(LiveEngine::new())
    }
}

/// Formats a byte count with binary units. Also used by the CLI-side helpers.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

pub fn format_rate(bytes_per_sec: u64) -> String {
    if bytes_per_sec == 0 {
        "0 B/s".to_string()
    } else {
        format!("{}/s", format_bytes(bytes_per_sec))
    }
}

pub fn format_eta(eta: Option<Duration>) -> String {
    match eta {
        None => "—".to_string(),
        Some(duration) => {
            let secs = duration.as_secs();
            if secs >= 3600 {
                format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
            } else if secs >= 60 {
                format!("{}m {:02}s", secs / 60, secs % 60)
            } else {
                format!("{secs}s")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_human_sizes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(999), "999 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_rate(0), "0 B/s");
        assert_eq!(format_eta(None), "—");
        assert_eq!(format_eta(Some(Duration::from_secs(75))), "1m 15s");
        assert_eq!(format_eta(Some(Duration::from_secs(3725))), "1h 02m");
    }

    #[test]
    fn totals_ignore_paused_rates() {
        let transfers = vec![
            TransferSnapshot {
                id: 1,
                name: "a".into(),
                direction: Direction::Download,
                status: TransferStatus::Active,
                total_bytes: 100,
                completed_bytes: 50,
                uploaded_bytes: 0,
                piece_length: 10,
                pieces: vec![PieceState::Have; 5].into(),
                peers: vec![],
                file_count: 1,
                folder_count: 0,
                rate_down: 10,
                rate_up: 0,
                eta: None,
                source: "peer".into(),
                error: None,
            },
            TransferSnapshot {
                id: 2,
                name: "b".into(),
                direction: Direction::Upload,
                status: TransferStatus::Paused,
                total_bytes: 100,
                completed_bytes: 100,
                uploaded_bytes: 200,
                piece_length: 10,
                pieces: vec![PieceState::Have; 10].into(),
                peers: vec![],
                file_count: 1,
                folder_count: 0,
                rate_down: 0,
                rate_up: 0,
                eta: None,
                source: "peer".into(),
                error: None,
            },
        ];
        let totals = totals_for(&transfers);
        assert_eq!(totals.active, 1);
        assert_eq!(totals.rate_down, 10);
        assert_eq!(totals.rate_up, 0);
        assert_eq!(transfers[0].percent(), 0.5);
        assert_eq!(transfers[0].have_count(), 5);
    }
}
