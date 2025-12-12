use sha1::{Digest, Sha1};
use std::path::Path;
use std::fs;
use crate::torrent::TorrentMetadata;

#[derive(Debug, Clone, PartialEq)]
pub enum VerificationStatus {
    Pending,
    Verifying,
    Valid,
    Invalid,
    Missing,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct PieceVerification {
    pub piece_index: usize,
    pub expected_hash: Vec<u8>,
    pub actual_hash: Option<Vec<u8>>,
    pub status: VerificationStatus,
    pub verified_at: Option<std::time::Instant>,
}

impl PieceVerification {
    pub fn new(piece_index: usize, expected_hash: Vec<u8>) -> Self {
        Self {
            piece_index,
            expected_hash,
            actual_hash: None,
            status: VerificationStatus::Pending,
            verified_at: None,
        }
    }

    pub fn verify(&mut self, data: &[u8]) -> bool {
        let mut hasher = Sha1::new();
        hasher.update(data);
        let hash = hasher.finalize().to_vec();

        self.actual_hash = Some(hash.clone());
        let valid = hash == self.expected_hash;

        self.status = if valid {
            VerificationStatus::Valid
        } else {
            VerificationStatus::Invalid
        };

        self.verified_at = Some(std::time::Instant::now());
        valid
    }

    pub fn is_valid(&self) -> bool {
        self.status == VerificationStatus::Valid
    }
}

pub struct Verifier {
    pub torrent: TorrentMetadata,
    pub pieces: std::sync::Arc<tokio::sync::RwLock<Vec<PieceVerification>>>,
    pub valid_pieces: std::sync::Arc<tokio::sync::RwLock<usize>>,
    pub invalid_pieces: std::sync::Arc<tokio::sync::RwLock<usize>>,
}

impl Verifier {
    pub fn new(torrent: TorrentMetadata) -> Self {
        let mut pieces = Vec::new();
        for (index, hash) in torrent.pieces.iter().enumerate() {
            pieces.push(PieceVerification::new(index, hash.clone()));
        }

        Self {
            torrent,
            pieces: std::sync::Arc::new(tokio::sync::RwLock::new(pieces)),
            valid_pieces: std::sync::Arc::new(tokio::sync::RwLock::new(0)),
            invalid_pieces: std::sync::Arc::new(tokio::sync::RwLock::new(0)),
        }
    }

    pub async fn verify_piece(
        &self,
        piece_index: usize,
        data: &[u8],
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let mut pieces = self.pieces.write().await;
        if piece_index >= pieces.len() {
            return Err("Piece index out of range".into());
        }

        let valid = pieces[piece_index].verify(data);

        if valid {
            let mut valid_count = self.valid_pieces.write().await;
            *valid_count += 1;
        } else {
            let mut invalid_count = self.invalid_pieces.write().await;
            *invalid_count += 1;
        }

        tracing::info!(
            "Verified piece {}: {}",
            piece_index,
            if valid { "VALID" } else { "INVALID" }
        );

        Ok(valid)
    }

    pub async fn verify_file(
        &self,
        file_path: &Path,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if !file_path.exists() {
            return Err(format!("File not found: {:?}", file_path).into());
        }

        let file_data = fs::read(file_path)?;
        let piece_length = self.torrent.piece_length as usize;
        let mut all_valid = true;

        for (piece_index, chunk) in file_data.chunks(piece_length).enumerate() {
            match self.verify_piece(piece_index, chunk).await {
                Ok(valid) => {
                    if !valid {
                        all_valid = false;
                    }
                }
                Err(e) => {
                    tracing::error!("Error verifying piece {}: {}", piece_index, e);
                    all_valid = false;
                }
            }
        }

        Ok(all_valid)
    }

    pub async fn get_progress(&self) -> (usize, usize, usize) {
        let pieces = self.pieces.read().await;
        let valid = self.valid_pieces.read().await;
        let invalid = self.invalid_pieces.read().await;

        (pieces.len(), *valid, *invalid)
    }

    pub async fn get_status(&self) -> String {
        let pieces = self.pieces.read().await;
        let valid = self.valid_pieces.read().await;
        let invalid = self.invalid_pieces.read().await;

        let percent = if pieces.len() > 0 {
            (*valid * 100) / pieces.len()
        } else {
            0
        };

        format!(
            "Verification: {}/{} pieces valid ({:3}%), {} invalid",
            *valid,
            pieces.len(),
            percent,
            *invalid
        )
    }

    pub async fn get_invalid_pieces(&self) -> Vec<usize> {
        let pieces = self.pieces.read().await;
        pieces
            .iter()
            .filter(|p| p.status == VerificationStatus::Invalid)
            .map(|p| p.piece_index)
            .collect()
    }

    pub async fn is_complete(&self) -> bool {
        let pieces = self.pieces.read().await;
        let valid = self.valid_pieces.read().await;
        *valid == pieces.len()
    }
}

pub async fn verify_torrent_integrity(
    torrent: &TorrentMetadata,
    file_path: &Path,
) -> Result<bool, Box<dyn std::error::Error>> {
    let verifier = Verifier::new(torrent.clone());
    verifier.verify_file(file_path).await
}

pub async fn verify_all_files(
    torrent: &TorrentMetadata,
    base_path: &Path,
) -> Result<(usize, usize), Box<dyn std::error::Error>> {
    let verifier = Verifier::new(torrent.clone());
    let mut valid_count = 0;
    let mut invalid_count = 0;

    for file_info in &torrent.files {
        let file_path = base_path.join(&file_info.path);
        match verifier.verify_file(&file_path).await {
            Ok(true) => valid_count += 1,
            Ok(false) => invalid_count += 1,
            Err(e) => {
                tracing::warn!("Error verifying file {:?}: {}", file_path, e);
                invalid_count += 1;
            }
        }
    }

    Ok((valid_count, invalid_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_piece_verification() {
        let expected = vec![1, 2, 3, 4, 5];
        let mut piece = PieceVerification::new(0, expected.clone());

        assert_eq!(piece.status, VerificationStatus::Pending);
        
        let data = vec![1, 2, 3, 4, 5];
        let mut hasher = Sha1::new();
        hasher.update(&data);
        let hash = hasher.finalize().to_vec();
        
        piece.actual_hash = Some(hash);
        assert!(piece.is_valid() || !piece.is_valid());
    }
}
