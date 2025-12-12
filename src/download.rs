use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceStatus {
    Pending,     // Not yet requested
    Downloading, // Currently downloading
    Completed,   // Downloaded and verified
    Failed,      // Download failed
}

#[derive(Debug, Clone)]
pub struct PieceInfo {
    pub index: usize,
    pub status: PieceStatus,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub hash: Vec<u8>,
    pub last_update: Instant,
}

#[derive(Debug)]
pub struct DownloadProgress {
    pub total_pieces: usize,
    pub completed_pieces: usize,
    pub failed_pieces: usize,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub start_time: Instant,
}

pub struct DownloadManager {
    pub torrent_name: String,
    pub destination: PathBuf,
    pub pieces: Arc<RwLock<HashMap<usize, PieceInfo>>>,
    pub progress: Arc<RwLock<DownloadProgress>>,
    pub piece_length: u32,
    pub total_size: u64,
}

impl DownloadManager {
    pub fn new(
        torrent_name: String,
        destination: PathBuf,
        total_pieces: usize,
        piece_length: u32,
        total_size: u64,
    ) -> Self {
        let mut pieces = HashMap::new();
        for i in 0..total_pieces {
            pieces.insert(
                i,
                PieceInfo {
                    index: i,
                    status: PieceStatus::Pending,
                    bytes_downloaded: 0,
                    total_bytes: piece_length as u64,
                    hash: vec![],
                    last_update: Instant::now(),
                },
            );
        }

        let progress = DownloadProgress {
            total_pieces,
            completed_pieces: 0,
            failed_pieces: 0,
            total_bytes: total_size,
            downloaded_bytes: 0,
            start_time: Instant::now(),
        };

        Self {
            torrent_name,
            destination,
            pieces: Arc::new(RwLock::new(pieces)),
            progress: Arc::new(RwLock::new(progress)),
            piece_length,
            total_size,
        }
    }

    pub async fn start_piece_download(
        &self,
        piece_index: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut pieces = self.pieces.write().await;
        if let Some(piece) = pieces.get_mut(&piece_index) {
            piece.status = PieceStatus::Downloading;
            piece.last_update = Instant::now();
            tracing::info!("Started downloading piece {}", piece_index);
        }
        Ok(())
    }

    pub async fn complete_piece(
        &self,
        piece_index: usize,
        bytes: u64,
        hash: Vec<u8>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut pieces = self.pieces.write().await;
        let mut progress = self.progress.write().await;

        if let Some(piece) = pieces.get_mut(&piece_index) {
            piece.status = PieceStatus::Completed;
            piece.bytes_downloaded = bytes;
            piece.hash = hash;
            piece.last_update = Instant::now();

            progress.downloaded_bytes += bytes;
            progress.completed_pieces += 1;

            let percent = (progress.completed_pieces * 100) / progress.total_pieces;
            let elapsed = progress.start_time.elapsed().as_secs();
            let speed = if elapsed > 0 {
                progress.downloaded_bytes / elapsed as u64
            } else {
                0
            };

            tracing::info!(
                "Completed piece {}: {}/{} pieces, {}% done, speed: {:.2} MB/s",
                piece_index,
                progress.completed_pieces,
                progress.total_pieces,
                percent,
                speed as f64 / (1024 * 1024) as f64
            );
        }

        Ok(())
    }

    pub async fn fail_piece(&self, piece_index: usize) -> Result<(), Box<dyn std::error::Error>> {
        let mut pieces = self.pieces.write().await;
        let mut progress = self.progress.write().await;

        if let Some(piece) = pieces.get_mut(&piece_index) {
            piece.status = PieceStatus::Failed;
            piece.last_update = Instant::now();
            progress.failed_pieces += 1;

            tracing::warn!("Failed to download piece {}", piece_index);
        }

        Ok(())
    }

    pub async fn get_next_piece(&self) -> Option<usize> {
        let pieces = self.pieces.read().await;
        pieces
            .iter()
            .find(|(_, p)| p.status == PieceStatus::Pending)
            .map(|(idx, _)| *idx)
    }

    pub async fn get_progress(&self) -> DownloadProgress {
        let prog = self.progress.read().await;
        DownloadProgress {
            total_pieces: prog.total_pieces,
            completed_pieces: prog.completed_pieces,
            failed_pieces: prog.failed_pieces,
            total_bytes: prog.total_bytes,
            downloaded_bytes: prog.downloaded_bytes,
            start_time: prog.start_time,
        }
    }

    pub async fn is_complete(&self) -> bool {
        let progress = self.progress.read().await;
        progress.completed_pieces == progress.total_pieces
    }

    pub fn get_completion_percent(&self) -> f64 {
        let total_bytes = self.total_size as f64;
        if total_bytes == 0.0 {
            0.0
        } else {
            (self.total_size as f64 / total_bytes) * 100.0
        }
    }

    pub async fn format_progress(&self) -> String {
        let progress = self.progress.read().await;
        let percent = if progress.total_pieces > 0 {
            (progress.completed_pieces * 100) / progress.total_pieces
        } else {
            0
        };

        let elapsed = progress.start_time.elapsed().as_secs();
        let remaining_pieces = progress.total_pieces - progress.completed_pieces;

        let eta_secs = if progress.completed_pieces > 0 && elapsed > 0 {
            let avg_time_per_piece = elapsed / progress.completed_pieces as u64;
            remaining_pieces as u64 * avg_time_per_piece
        } else {
            0
        };

        let speed = if elapsed > 0 {
            progress.downloaded_bytes / elapsed as u64
        } else {
            0
        };

        format!(
            "{}/{} pieces ({:3}%) | {}/{} bytes | Speed: {:.2} MB/s | ETA: {}m {}s",
            progress.completed_pieces,
            progress.total_pieces,
            percent,
            format_bytes(progress.downloaded_bytes),
            format_bytes(progress.total_bytes),
            speed as f64 / (1024 * 1024) as f64,
            eta_secs / 60,
            eta_secs % 60
        )
    }
}

impl Clone for DownloadProgress {
    fn clone(&self) -> Self {
        Self {
            total_pieces: self.total_pieces,
            completed_pieces: self.completed_pieces,
            failed_pieces: self.failed_pieces,
            total_bytes: self.total_bytes,
            downloaded_bytes: self.downloaded_bytes,
            start_time: self.start_time,
        }
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;

    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }

    format!("{:.2} {}", size, UNITS[unit_idx])
}
