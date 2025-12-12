use crate::torrent::TorrentMetadata;
use std::path::Path;
use std::fs;

pub struct TorrentStats {
    pub total_size: u64,
    pub piece_count: usize,
    pub file_count: usize,
    pub average_piece_size: u64,
}

impl TorrentStats {
    pub fn from_metadata(torrent: &TorrentMetadata) -> Self {
        let file_count = torrent.files.len();
        let piece_count = torrent.pieces.len();
        let average_piece_size = if piece_count > 0 {
            torrent.size / piece_count as u64
        } else {
            0
        };

        Self {
            total_size: torrent.size,
            piece_count,
            file_count,
            average_piece_size,
        }
    }

    pub fn format_size(bytes: u64) -> String {
        const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
        let mut size = bytes as f64;
        let mut unit_idx = 0;

        while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
            size /= 1024.0;
            unit_idx += 1;
        }

        format!("{:.2} {}", size, UNITS[unit_idx])
    }
}

pub fn verify_torrent_files(
    torrent: &TorrentMetadata,
    base_path: &Path,
) -> Result<bool, Box<dyn std::error::Error>> {
    for file_info in &torrent.files {
        let file_path = base_path.join(&file_info.path);
        
        if !file_path.exists() {
            tracing::warn!("File missing: {:?}", file_path);
            return Ok(false);
        }

        let metadata = fs::metadata(&file_path)?;
        if metadata.len() != file_info.length {
            tracing::warn!(
                "File size mismatch: {:?} (expected: {}, got: {})",
                file_path,
                file_info.length,
                metadata.len()
            );
            return Ok(false);
        }
    }

    Ok(true)
}
