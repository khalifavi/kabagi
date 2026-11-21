use crate::torrent::TorrentMetadata;
use sha1::{Digest, Sha1};
use std::fs;
use std::path::Path;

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

/// Verify every piece hash using the same per-file piece layout that
/// `TorrentClient::create_torrent` produces.
pub fn verify_torrent_hashes(torrent: &TorrentMetadata, source_path: &Path) -> Result<(), String> {
    if torrent.piece_length == 0 {
        return Err("torrent has a zero piece length".to_string());
    }

    let base = if source_path.is_file() {
        source_path.parent().unwrap_or(source_path)
    } else {
        source_path
    };
    let piece_length = torrent.piece_length as usize;
    let mut piece_index = 0usize;

    for file in &torrent.files {
        let path = base.join(&file.path);
        let metadata =
            fs::metadata(&path).map_err(|error| format!("cannot read {:?}: {error}", path))?;
        if metadata.len() != file.length {
            return Err(format!(
                "size mismatch for {:?}: expected {}, got {}",
                path,
                file.length,
                metadata.len()
            ));
        }

        let content =
            fs::read(&path).map_err(|error| format!("cannot read {:?}: {error}", path))?;
        for chunk in content.chunks(piece_length) {
            let expected = torrent
                .pieces
                .get(piece_index)
                .ok_or_else(|| format!("torrent has too few piece hashes (at {piece_index})"))?;
            let mut hasher = Sha1::new();
            hasher.update(chunk);
            let actual = hasher.finalize().to_vec();
            if actual != *expected {
                return Err(format!(
                    "piece {piece_index} in {:?} does not match its hash",
                    path
                ));
            }
            piece_index += 1;
        }
    }

    if piece_index != torrent.pieces.len() {
        return Err(format!(
            "torrent has {} piece hashes but {} were checked",
            torrent.pieces.len(),
            piece_index
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torrent::TorrentClient;

    #[test]
    fn verifies_multi_file_piece_hashes() {
        let dir = std::env::temp_dir().join(format!("kabagi-verify-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.txt"), b"hello world").unwrap();
        fs::write(dir.join("sub/b.bin"), vec![7u8; 40_000]).unwrap();

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let metadata = runtime
            .block_on(TorrentClient::new(0).create_torrent(&dir, 16_384))
            .unwrap();

        assert!(verify_torrent_hashes(&metadata, &dir).is_ok());

        fs::write(dir.join("a.txt"), b"tampered").unwrap();
        assert!(verify_torrent_hashes(&metadata, &dir).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
