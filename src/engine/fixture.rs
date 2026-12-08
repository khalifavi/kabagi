//! Deterministic development data for the Transfers screen.
//!
//! Enabled only with `--fixture`. It advances piece state on a timer so the
//! PieceMap and rate displays can be exercised before the real transfer layer
//! exists. The UI labels the mode clearly.

use super::{
    AppSettings, Direction, DiscoveryState, Engine, EngineCommand, EngineMode, EngineSnapshot,
    PeerProgress, PeerSnapshot, PieceState, ShareSnapshot, ShareStatus, TransferId,
    TransferSnapshot, TransferStatus, totals_for,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tokio::sync::watch;

const TICK: Duration = Duration::from_millis(250);
const IN_FLIGHT_TARGET: usize = 6;
const PIECES_PER_TICK: usize = 24;

struct FixtureEntry {
    transfer: TransferSnapshot,
    base_rate_down: u64,
    base_rate_up: u64,
}

struct FixtureState {
    entries: Vec<FixtureEntry>,
    shares: Vec<ShareSnapshot>,
    next_share_id: u64,
    settings: AppSettings,
    discovery: DiscoveryState,
    tick: u64,
}

impl FixtureState {
    fn new() -> Self {
        let mut entries = Vec::new();

        entries.push(FixtureEntry {
            transfer: make_download(
                1,
                "raw-footage",
                16_384,
                524_288,
                0.62,
                "studio-imac",
                vec![
                    peer("studio-imac", "192.168.1.22", 0.61, 8_100_000, 0),
                    peer("raspi-nas", "192.168.1.40", 0.44, 4_300_000, 0),
                    peer("alif-laptop", "192.168.1.14", 0.62, 0, 0),
                ],
                1_284,
                12,
            ),
            base_rate_down: 8_100_000,
            base_rate_up: 0,
        });

        entries.push(FixtureEntry {
            transfer: make_download(
                2,
                "photos-2026",
                2_560,
                262_144,
                0.18,
                "pixel-7",
                vec![peer("pixel-7", "192.168.1.31", 0.18, 3_600_000, 0)],
                2_560,
                1,
            ),
            base_rate_down: 3_600_000,
            base_rate_up: 0,
        });

        entries.push(FixtureEntry {
            transfer: make_upload(
                3,
                "design-assets",
                147,
                8_388_608,
                vec![
                    peer("studio-imac", "192.168.1.22", 1.0, 0, 1_000_000),
                    peer("alif-laptop", "192.168.1.14", 1.0, 0, 220_000),
                ],
                147,
                8,
            ),
            base_rate_down: 0,
            base_rate_up: 1_220_000,
        });

        Self {
            entries,
            shares: fixture_shares(),
            next_share_id: 4,
            settings: AppSettings {
                instance_name: "alif-laptop".to_string(),
                ..AppSettings::default()
            },
            discovery: DiscoveryState {
                discovering: true,
                peer_id: "KABAGI-7F3A".to_string(),
                interface: "eth0 · 192.168.1.5".to_string(),
                service: "_kabagi._tcp".to_string(),
                peers_online: 4,
                last_scan: Some(std::time::Instant::now()),
                error: None,
            },
            tick: 0,
        }
    }

    fn snapshot(&self) -> EngineSnapshot {
        let transfers = self
            .entries
            .iter()
            .map(|entry| entry.transfer.clone())
            .collect();
        let mut snapshot = EngineSnapshot {
            mode: EngineMode::Fixture,
            discovery: self.discovery.clone(),
            peers: fixture_peers(),
            transfers,
            totals: totals_for(&[]),
            shares: self.shares.clone(),
            settings: self.settings.clone(),
            notice: Some("Fixture data — not a live transfer.".to_string()),
        };
        snapshot.recompute_totals();
        snapshot
    }

    fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        for entry in &mut self.entries {
            let transfer = &mut entry.transfer;

            // Verification is a one-tick visual state in fixture mode.
            if transfer
                .pieces
                .iter()
                .any(|piece| *piece == PieceState::Verifying)
            {
                for piece in Arc::make_mut(&mut transfer.pieces).iter_mut() {
                    if *piece == PieceState::Verifying {
                        *piece = PieceState::Have;
                    }
                }
            }

            if transfer.status != TransferStatus::Active {
                transfer.rate_down = 0;
                transfer.rate_up = 0;
                transfer.eta = None;
                continue;
            }

            if transfer.direction == Direction::Download {
                let moved = advance_pieces(
                    &mut transfer.pieces,
                    PIECES_PER_TICK,
                    self.tick as usize * 331,
                );
                if moved > 0 {
                    transfer.completed_bytes = (transfer.completed_bytes
                        + moved as u64 * transfer.piece_length as u64)
                        .min(transfer.total_bytes);
                }

                let have = transfer
                    .pieces
                    .iter()
                    .filter(|piece| **piece == PieceState::Have)
                    .count();
                if have == transfer.piece_count() {
                    transfer.status = TransferStatus::Complete;
                    transfer.rate_down = 0;
                    transfer.eta = None;
                } else {
                    // Small deterministic jitter so the status bar is not static.
                    let jitter = (self.tick % 5) * 120_000;
                    transfer.rate_down = entry.base_rate_down + jitter;
                    let remaining = transfer
                        .total_bytes
                        .saturating_sub(transfer.completed_bytes);
                    transfer.eta = if transfer.rate_down > 0 {
                        Some(Duration::from_secs(remaining / transfer.rate_down))
                    } else {
                        None
                    };
                }
            } else {
                transfer.rate_up = entry.base_rate_up;
                transfer.uploaded_bytes = transfer
                    .uploaded_bytes
                    .saturating_add(entry.base_rate_up / 4);
            }
        }
    }

    fn dispatch(&mut self, command: EngineCommand) {
        match command {
            EngineCommand::Pause(id) => self.set_paused(Some(id), true),
            EngineCommand::Resume(id) => self.set_paused(Some(id), false),
            EngineCommand::Cancel(id) => {
                if let Some(entry) = self.entries.iter_mut().find(|e| e.transfer.id == id) {
                    entry.transfer.status = TransferStatus::Failed;
                    entry.transfer.error = Some("Cancelled (fixture)".to_string());
                    entry.transfer.rate_down = 0;
                    entry.transfer.rate_up = 0;
                    entry.transfer.eta = None;
                }
            }
            EngineCommand::PauseAll => self.set_paused(None, true),
            EngineCommand::ResumeAll => self.set_paused(None, false),
            EngineCommand::Verify(id) => {
                if let Some(entry) = self.entries.iter_mut().find(|e| e.transfer.id == id) {
                    for piece in Arc::make_mut(&mut entry.transfer.pieces).iter_mut() {
                        if *piece == PieceState::Have {
                            *piece = PieceState::Verifying;
                        }
                    }
                }
            }
            EngineCommand::RefreshDiscovery => {
                self.discovery.last_scan = Some(std::time::Instant::now());
            }
            EngineCommand::CreateShare(path) => {
                let id = self.next_share_id;
                self.next_share_id += 1;
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| "share".to_string());
                self.shares.push(ShareSnapshot {
                    id,
                    name,
                    path: path.to_string_lossy().to_string(),
                    total_bytes: 16 * 1024 * 1024,
                    piece_length: 262_144,
                    pieces: vec![PieceState::Have; 64].into(),
                    file_count: 65,
                    folder_count: 1,
                    status: ShareStatus::Ready,
                    notice: Some("Added in fixture mode.".to_string()),
                    error: None,
                });
            }
            EngineCommand::RemoveShare(id) => {
                self.shares.retain(|share| share.id != id);
            }
            EngineCommand::VerifyShare(id) => {
                if let Some(share) = self.shares.iter_mut().find(|share| share.id == id) {
                    share.status = ShareStatus::Ready;
                    share.notice = Some("All pieces verified (fixture).".to_string());
                    share.error = None;
                }
            }
            EngineCommand::UpdateSettings(settings) => {
                self.settings = settings.normalized();
                self.discovery.discovering = self.settings.discovery_enabled;
                self.discovery.last_scan = Some(std::time::Instant::now());
            }
        }
    }

    fn set_paused(&mut self, id: Option<TransferId>, paused: bool) {
        for entry in &mut self.entries {
            if id.is_none() || Some(entry.transfer.id) == id {
                match (paused, entry.transfer.status) {
                    (true, TransferStatus::Active) => {
                        entry.transfer.status = TransferStatus::Paused;
                        entry.transfer.rate_down = 0;
                        entry.transfer.rate_up = 0;
                        entry.transfer.eta = None;
                    }
                    (false, TransferStatus::Paused) => {
                        entry.transfer.status = TransferStatus::Active;
                        entry.transfer.rate_down = entry.base_rate_down;
                        entry.transfer.rate_up = entry.base_rate_up;
                    }
                    _ => {}
                }
            }
        }
    }
}

fn advance_pieces(pieces: &mut Arc<[PieceState]>, limit: usize, start: usize) -> usize {
    let pieces = Arc::make_mut(pieces);
    let mut moved = 0;
    for piece in pieces.iter_mut() {
        if *piece == PieceState::InFlight && moved < limit {
            *piece = PieceState::Have;
            moved += 1;
        }
    }

    let count = pieces.len();
    if count == 0 {
        return moved;
    }

    let mut in_flight = pieces
        .iter()
        .filter(|piece| **piece == PieceState::InFlight)
        .count();
    let mut scanned = 0;
    while in_flight < IN_FLIGHT_TARGET && scanned < count {
        let index = (start + scanned) % count;
        if pieces[index] == PieceState::Missing {
            pieces[index] = PieceState::InFlight;
            in_flight += 1;
        }
        scanned += 1;
    }
    moved
}

fn fixture_shares() -> Vec<ShareSnapshot> {
    vec![
        make_share(
            1,
            "design-assets",
            "/home/alif/Design/assets",
            147,
            8_388_608,
            147,
            8,
        ),
        make_share(
            2,
            "raw-footage",
            "/home/alif/Video/raw-footage",
            16_384,
            524_288,
            1_284,
            12,
        ),
        make_share(
            3,
            "photos-2026",
            "/home/alif/Pictures/2026",
            2_560,
            262_144,
            2_560,
            1,
        ),
    ]
}

fn make_share(
    id: u64,
    name: &str,
    path: &str,
    piece_count: usize,
    piece_length: u32,
    file_count: usize,
    folder_count: usize,
) -> ShareSnapshot {
    ShareSnapshot {
        id,
        name: name.to_string(),
        path: path.to_string(),
        total_bytes: piece_count as u64 * piece_length as u64,
        piece_length,
        pieces: vec![PieceState::Have; piece_count].into(),
        file_count,
        folder_count,
        status: ShareStatus::Ready,
        notice: None,
        error: None,
    }
}

fn fixture_peers() -> Vec<PeerSnapshot> {
    vec![
        PeerSnapshot {
            id: "alif-laptop._kabagi._tcp.local.".to_string(),
            name: "alif-laptop".to_string(),
            address: "192.168.1.14".to_string(),
            port: 6881,
            share: Some("design-assets".to_string()),
            version: Some("0.1".to_string()),
            online: true,
        },
        PeerSnapshot {
            id: "studio-imac._kabagi._tcp.local.".to_string(),
            name: "studio-imac".to_string(),
            address: "192.168.1.22".to_string(),
            port: 6881,
            share: Some("raw-footage".to_string()),
            version: Some("0.1".to_string()),
            online: true,
        },
        PeerSnapshot {
            id: "raspi-nas._kabagi._tcp.local.".to_string(),
            name: "raspi-nas".to_string(),
            address: "192.168.1.40".to_string(),
            port: 6881,
            share: None,
            version: Some("0.1".to_string()),
            online: true,
        },
        PeerSnapshot {
            id: "pixel-7._kabagi._tcp.local.".to_string(),
            name: "pixel-7".to_string(),
            address: "192.168.1.31".to_string(),
            port: 6881,
            share: Some("photos-2026".to_string()),
            version: Some("0.1".to_string()),
            online: true,
        },
    ]
}

fn peer(name: &str, address: &str, progress: f32, rate_down: u64, rate_up: u64) -> PeerProgress {
    PeerProgress {
        name: name.to_string(),
        address: address.to_string(),
        progress,
        rate_down,
        rate_up,
    }
}

fn make_pieces(count: usize, have_ratio: f32) -> Arc<[PieceState]> {
    // Spread have/missing states with a golden-ratio sequence so the piece map
    // shows a representative mix instead of a solid block at the top.
    let mut pieces = Vec::with_capacity(count);
    for index in 0..count {
        let score = ((index as f32 + 0.5) * 0.618_034).fract();
        pieces.push(if score < have_ratio {
            PieceState::Have
        } else {
            PieceState::Missing
        });
    }

    let mut in_flight = 0;
    for piece in &mut pieces {
        if in_flight >= IN_FLIGHT_TARGET {
            break;
        }
        if *piece == PieceState::Missing {
            *piece = PieceState::InFlight;
            in_flight += 1;
        }
    }
    pieces.into()
}

fn make_download(
    id: TransferId,
    name: &str,
    piece_count: usize,
    piece_length: u32,
    have_ratio: f32,
    source: &str,
    peers: Vec<PeerProgress>,
    file_count: usize,
    folder_count: usize,
) -> TransferSnapshot {
    let total_bytes = piece_count as u64 * piece_length as u64;
    let pieces = make_pieces(piece_count, have_ratio);
    let completed_bytes = pieces
        .iter()
        .filter(|piece| **piece == PieceState::Have)
        .count() as u64
        * piece_length as u64;
    let rate_down = peers.iter().map(|peer| peer.rate_down).sum();
    TransferSnapshot {
        id,
        name: name.to_string(),
        direction: Direction::Download,
        status: TransferStatus::Active,
        total_bytes,
        completed_bytes,
        uploaded_bytes: 0,
        piece_length,
        pieces,
        peers,
        file_count,
        folder_count,
        rate_down,
        rate_up: 0,
        eta: if rate_down > 0 {
            Some(Duration::from_secs(
                total_bytes.saturating_sub(completed_bytes) / rate_down,
            ))
        } else {
            None
        },
        source: source.to_string(),
        error: None,
    }
}

fn make_upload(
    id: TransferId,
    name: &str,
    piece_count: usize,
    piece_length: u32,
    peers: Vec<PeerProgress>,
    file_count: usize,
    folder_count: usize,
) -> TransferSnapshot {
    let total_bytes = piece_count as u64 * piece_length as u64;
    TransferSnapshot {
        id,
        name: name.to_string(),
        direction: Direction::Upload,
        status: TransferStatus::Active,
        total_bytes,
        completed_bytes: total_bytes,
        uploaded_bytes: 340 * 1024 * 1024,
        piece_length,
        pieces: vec![PieceState::Have; piece_count].into(),
        peers,
        file_count,
        folder_count,
        rate_down: 0,
        rate_up: 1_220_000,
        eta: None,
        source: "this device".to_string(),
        error: None,
    }
}

pub struct FixtureEngine {
    sender: watch::Sender<Arc<EngineSnapshot>>,
    /// Kept alive so `send` never sees a closed channel between UI subscriptions.
    _receiver: watch::Receiver<Arc<EngineSnapshot>>,
    state: Arc<Mutex<FixtureState>>,
    stop: Arc<AtomicBool>,
}

impl FixtureEngine {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(FixtureState::new()));
        let initial = Arc::new(state.lock().unwrap().snapshot());
        let (sender, receiver) = watch::channel(initial);

        let stop = Arc::new(AtomicBool::new(false));
        let thread_state = Arc::clone(&state);
        let thread_sender = sender.clone();
        let thread_stop = Arc::clone(&stop);

        thread::Builder::new()
            .name("kabagi-fixture".to_string())
            .spawn(move || {
                while !thread_stop.load(Ordering::Relaxed) {
                    thread::sleep(TICK);
                    let mut state = thread_state.lock().unwrap();
                    state.tick();
                    let snapshot = Arc::new(state.snapshot());
                    let _ = thread_sender.send(snapshot);
                }
            })
            .ok();

        Self {
            sender,
            _receiver: receiver,
            state,
            stop,
        }
    }
}

impl Drop for FixtureEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Default for FixtureEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine for FixtureEngine {
    fn snapshot(&self) -> Arc<EngineSnapshot> {
        self.sender.borrow().clone()
    }

    fn subscribe(&self) -> watch::Receiver<Arc<EngineSnapshot>> {
        self.sender.subscribe()
    }

    fn dispatch(&self, command: EngineCommand) {
        let mut state = self.state.lock().expect("fixture state poisoned");
        state.dispatch(command);
        let snapshot = Arc::new(state.snapshot());
        drop(state);
        let _ = self.sender.send(snapshot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_has_downloads_and_an_upload() {
        let engine = FixtureEngine::new();
        let snapshot = engine.snapshot();
        assert_eq!(snapshot.mode, EngineMode::Fixture);
        assert_eq!(snapshot.transfers.len(), 3);
        assert_eq!(snapshot.totals.active, 3);
        assert_eq!(
            snapshot
                .transfers
                .iter()
                .filter(|transfer| transfer.direction == Direction::Download)
                .count(),
            2
        );
        assert!(
            snapshot
                .transfers
                .iter()
                .all(|transfer| !transfer.pieces.is_empty())
        );
        assert!(snapshot.notice.is_some());
    }

    #[test]
    fn pause_and_resume_round_trip() {
        let engine = FixtureEngine::new();
        let id = engine.snapshot().transfers[0].id;

        engine.dispatch(EngineCommand::Pause(id));
        let paused = engine.snapshot();
        let transfer = paused.selected(Some(id)).unwrap();
        assert_eq!(transfer.status, TransferStatus::Paused);
        assert_eq!(transfer.rate_down, 0);
        assert_eq!(paused.totals.active, 2);

        engine.dispatch(EngineCommand::Resume(id));
        let resumed = engine.snapshot();
        assert_eq!(
            resumed.selected(Some(id)).unwrap().status,
            TransferStatus::Active
        );
    }

    #[test]
    fn share_commands_update_the_library() {
        let engine = FixtureEngine::new();
        assert_eq!(engine.snapshot().shares.len(), 3);

        engine.dispatch(EngineCommand::CreateShare(std::path::PathBuf::from(
            "/tmp/kabagi-fixture-share",
        )));
        let snapshot = engine.snapshot();
        assert_eq!(snapshot.shares.len(), 4);
        let id = snapshot.shares.last().unwrap().id;

        engine.dispatch(EngineCommand::VerifyShare(id));
        let verified = engine.snapshot();
        let share = verified.shares.iter().find(|share| share.id == id).unwrap();
        assert_eq!(share.status, ShareStatus::Ready);
        assert!(share.notice.is_some());

        engine.dispatch(EngineCommand::RemoveShare(id));
        assert_eq!(engine.snapshot().shares.len(), 3);
    }

    #[test]
    fn cancel_marks_failed() {
        let engine = FixtureEngine::new();
        let id = engine.snapshot().transfers[1].id;
        engine.dispatch(EngineCommand::Cancel(id));
        let snapshot = engine.snapshot();
        let transfer = snapshot.selected(Some(id)).unwrap();
        assert_eq!(transfer.status, TransferStatus::Failed);
        assert!(transfer.error.is_some());
    }
}
