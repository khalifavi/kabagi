use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadStatus {
    Idle,       // Not uploaded yet
    Uploading,  // Currently being uploaded
    Completed,  // Successfully uploaded
    Failed,     // Upload failed
}

#[derive(Debug, Clone)]
pub struct PeerUploadState {
    pub peer_id: String,
    pub pieces_sent: usize,
    pub bytes_sent: u64,
    pub last_activity: std::time::Instant,
}

#[derive(Debug)]
pub struct UploadManager {
    pub torrent_name: String,
    pub total_pieces: usize,
    pub piece_length: u32,
    pub total_size: u64,
    pub peer_states: Arc<RwLock<HashMap<String, PeerUploadState>>>,
    pub upload_counts: Arc<RwLock<HashMap<usize, usize>>>,
}

impl UploadManager {
    pub fn new(
        torrent_name: String,
        total_pieces: usize,
        piece_length: u32,
        total_size: u64,
    ) -> Self {
        let mut upload_counts = HashMap::new();
        for i in 0..total_pieces {
            upload_counts.insert(i, 0);
        }

        Self {
            torrent_name,
            total_pieces,
            piece_length,
            total_size,
            peer_states: Arc::new(RwLock::new(HashMap::new())),
            upload_counts: Arc::new(RwLock::new(upload_counts)),
        }
    }

    pub async fn add_peer(&self, peer_id: String) -> Result<(), Box<dyn std::error::Error>> {
        let mut peers = self.peer_states.write().await;
        peers.insert(
            peer_id.clone(),
            PeerUploadState {
                peer_id: peer_id.clone(),
                pieces_sent: 0,
                bytes_sent: 0,
                last_activity: std::time::Instant::now(),
            },
        );
        tracing::info!("Added peer {} for uploading", peer_id);
        Ok(())
    }

    pub async fn record_upload(
        &self,
        peer_id: &str,
        piece_index: usize,
        bytes: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut peers = self.peer_states.write().await;
        if let Some(state) = peers.get_mut(peer_id) {
            state.pieces_sent += 1;
            state.bytes_sent += bytes;
            state.last_activity = std::time::Instant::now();
        }

        let mut counts = self.upload_counts.write().await;
        *counts.entry(piece_index).or_insert(0) += 1;

        tracing::debug!(
            "Uploaded piece {} to peer {}: {} bytes",
            piece_index,
            peer_id,
            bytes
        );

        Ok(())
    }

    pub async fn remove_peer(&self, peer_id: &str) -> Result<(), Box<dyn std::error::Error>> {
        let mut peers = self.peer_states.write().await;
        peers.remove(peer_id);
        tracing::info!("Removed peer {} from uploading", peer_id);
        Ok(())
    }

    pub async fn get_peer_stats(&self, peer_id: &str) -> Option<PeerUploadState> {
        let peers = self.peer_states.read().await;
        peers.get(peer_id).cloned()
    }

    pub async fn get_piece_popularity(&self, piece_index: usize) -> usize {
        let counts = self.upload_counts.read().await;
        *counts.get(&piece_index).unwrap_or(&0)
    }

    pub async fn get_total_uploaded(&self) -> u64 {
        let peers = self.peer_states.read().await;
        peers.values().map(|p| p.bytes_sent).sum()
    }

    pub async fn get_active_peers(&self) -> usize {
        let peers = self.peer_states.read().await;
        peers.len()
    }

    pub async fn format_stats(&self) -> String {
        let peers = self.peer_states.read().await;
        let total_uploaded: u64 = peers.values().map(|p| p.bytes_sent).sum();
        let total_pieces_sent: usize = peers.values().map(|p| p.pieces_sent).sum();

        format!(
            "Active Peers: {} | Total Uploaded: {:.2} MB | Pieces Sent: {} | Avg per Peer: {:.2} MB",
            peers.len(),
            total_uploaded as f64 / (1024 * 1024) as f64,
            total_pieces_sent,
            if peers.is_empty() {
                0.0
            } else {
                total_uploaded as f64 / (1024 * 1024) as f64 / peers.len() as f64
            }
        )
    }
}
