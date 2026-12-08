pub mod dashboard;
pub mod discovery;
pub mod download;
pub mod engine;
pub mod peers;
pub mod piece_geometry;
pub mod protocol;
pub mod torrent;
pub mod torrent_utils;
pub mod transfer;
pub mod upload;
pub mod verify;
pub mod wire;

#[cfg(feature = "gui")]
pub mod ui;

pub use dashboard::{DashboardState, ProgressDisplay};
pub use discovery::{DiscoveredPeer, DiscoveryService, PeerInfo};
pub use download::{DownloadManager, PieceInfo, PieceStatus};
pub use engine::{
    AppSettings, Direction, DiscoveryState, Engine, EngineCommand, EngineMode, EngineSnapshot,
    PeerProgress, PeerSnapshot, PieceState, ShareSnapshot, ShareStatus, TransferSnapshot,
    TransferStatus, TransferTotals,
};
pub use peers::{PeerConnection, PeerManager, PeerMessage};
pub use piece_geometry::PieceGrid;
pub use protocol::{DataTransfer, PeerDownloadSession, PieceDownloader};
pub use torrent::{FileInfo, TorrentClient, TorrentMetadata};
pub use torrent_utils::{TorrentStats, verify_torrent_files};
pub use transfer::{PieceData, PieceRequest, TransferManager, TransferSession};
pub use upload::{UploadManager, UploadStatus};
pub use verify::{PieceVerification, VerificationStatus, Verifier};
pub use wire::{WireMessage, WireProtocol};
