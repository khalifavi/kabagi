use crate::peers::PeerConnection;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone)]
pub struct PieceRequest {
    pub piece_index: usize,
    pub offset: u32,
    pub length: u32,
}

#[derive(Debug, Clone)]
pub struct PieceData {
    pub piece_index: usize,
    pub offset: u32,
    pub data: Vec<u8>,
}

pub struct TransferSession {
    pub peer_id: String,
    pub connection: PeerConnection,
    pub requests: Arc<RwLock<Vec<PieceRequest>>>,
    pub completed_pieces: Arc<RwLock<HashMap<usize, Vec<u8>>>>,
}

impl TransferSession {
    pub fn new(peer_id: String, connection: PeerConnection) -> Self {
        Self {
            peer_id,
            connection,
            requests: Arc::new(RwLock::new(Vec::new())),
            completed_pieces: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn add_request(
        &self,
        request: PieceRequest,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let piece_idx = request.piece_index;
        let mut requests = self.requests.write().await;
        requests.push(request);
        tracing::debug!(
            "Added request to peer {}: piece {}",
            self.peer_id,
            piece_idx
        );
        Ok(())
    }

    pub async fn get_next_request(&self) -> Option<PieceRequest> {
        let mut requests = self.requests.write().await;
        if requests.is_empty() {
            None
        } else {
            Some(requests.remove(0))
        }
    }

    pub async fn store_piece_data(
        &self,
        piece_index: usize,
        data: Vec<u8>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut pieces = self.completed_pieces.write().await;
        pieces.insert(piece_index, data);
        tracing::info!("Stored piece {} from peer {}", piece_index, self.peer_id);
        Ok(())
    }

    pub async fn get_piece_data(&self, piece_index: usize) -> Option<Vec<u8>> {
        let pieces = self.completed_pieces.read().await;
        pieces.get(&piece_index).cloned()
    }

    pub async fn pending_requests(&self) -> usize {
        let requests = self.requests.read().await;
        requests.len()
    }

    pub async fn received_pieces(&self) -> usize {
        let pieces = self.completed_pieces.read().await;
        pieces.len()
    }

    pub async fn clear_requests(&self) {
        let mut requests = self.requests.write().await;
        requests.clear();
    }
}

pub struct TransferManager {
    pub sessions: Arc<RwLock<HashMap<String, TransferSession>>>,
}

impl TransferManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn create_session(
        &self,
        peer_id: String,
        connection: PeerConnection,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let session = TransferSession::new(peer_id.clone(), connection);
        let mut sessions = self.sessions.write().await;
        sessions.insert(peer_id.clone(), session);
        tracing::info!("Created transfer session for peer {}", peer_id);
        Ok(())
    }

    pub async fn get_session(&self, peer_id: &str) -> Option<Arc<RwLock<TransferSession>>> {
        let sessions = self.sessions.read().await;
        sessions.get(peer_id).map(|s| {
            Arc::new(RwLock::new(TransferSession {
                peer_id: s.peer_id.clone(),
                connection: s.connection.clone(),
                requests: Arc::clone(&s.requests),
                completed_pieces: Arc::clone(&s.completed_pieces),
            }))
        })
    }

    pub async fn remove_session(&self, peer_id: &str) -> bool {
        let mut sessions = self.sessions.write().await;
        sessions.remove(peer_id).is_some()
    }

    pub async fn get_active_sessions(&self) -> usize {
        let sessions = self.sessions.read().await;
        sessions.len()
    }

    pub async fn broadcast_piece_request(
        &self,
        piece_index: usize,
        offset: u32,
        length: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let request = PieceRequest {
            piece_index,
            offset,
            length,
        };

        let sessions = self.sessions.read().await;
        for session in sessions.values() {
            session.add_request(request.clone()).await?;
        }

        tracing::debug!(
            "Broadcast request for piece {} to {} peers",
            piece_index,
            sessions.len()
        );

        Ok(())
    }

    pub async fn get_transferred_data(&self) -> u64 {
        let sessions = self.sessions.read().await;
        let mut total = 0u64;

        for session in sessions.values() {
            let pieces = session.completed_pieces.read().await;
            for data in pieces.values() {
                total += data.len() as u64;
            }
        }

        total
    }

    pub async fn format_stats(&self) -> String {
        let sessions = self.sessions.read().await;
        let mut total_pieces = 0usize;
        let mut total_data = 0u64;

        for session in sessions.values() {
            let pieces = session.completed_pieces.read().await;
            total_pieces += pieces.len();
            for data in pieces.values() {
                total_data += data.len() as u64;
            }
        }

        format!(
            "Active Sessions: {} | Total Pieces Received: {} | Total Data: {:.2} MB",
            sessions.len(),
            total_pieces,
            total_data as f64 / (1024 * 1024) as f64
        )
    }
}
