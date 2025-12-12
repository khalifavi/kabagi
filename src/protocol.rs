use crate::wire::WireMessage;
use crate::download::DownloadManager;
use crate::upload::UploadManager;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::net::TcpStream;
use tokio::io::AsyncWriteExt;
use bytes::BytesMut;

pub struct PieceDownloader {
    pub piece_index: usize,
    pub offset: u32,
    pub length: u32,
    pub data: Vec<u8>,
    pub completed: bool,
}

impl PieceDownloader {
    pub fn new(piece_index: usize, offset: u32, length: u32) -> Self {
        Self {
            piece_index,
            offset,
            length,
            data: Vec::with_capacity(length as usize),
            completed: false,
        }
    }

    pub fn add_data(&mut self, chunk: Vec<u8>) {
        self.data.extend_from_slice(&chunk);
        if self.data.len() >= self.length as usize {
            self.completed = true;
        }
    }

    pub fn is_complete(&self) -> bool {
        self.completed && self.data.len() == self.length as usize
    }
}

pub struct PeerDownloadSession {
    pub peer_id: String,
    pub socket: Arc<RwLock<Option<TcpStream>>>,
    pub buffer: Arc<RwLock<BytesMut>>,
    pub current_piece: Arc<RwLock<Option<PieceDownloader>>>,
    pub is_interested: Arc<RwLock<bool>>,
    pub is_choking: Arc<RwLock<bool>>,
    pub remote_interested: Arc<RwLock<bool>>,
    pub remote_choking: Arc<RwLock<bool>>,
}

impl PeerDownloadSession {
    pub fn new(peer_id: String) -> Self {
        Self {
            peer_id,
            socket: Arc::new(RwLock::new(None)),
            buffer: Arc::new(RwLock::new(BytesMut::with_capacity(8192))),
            current_piece: Arc::new(RwLock::new(None)),
            is_interested: Arc::new(RwLock::new(false)),
            is_choking: Arc::new(RwLock::new(true)),
            remote_interested: Arc::new(RwLock::new(false)),
            remote_choking: Arc::new(RwLock::new(true)),
        }
    }

    pub async fn set_socket(&self, socket: TcpStream) {
        let mut s = self.socket.write().await;
        *s = Some(socket);
        tracing::info!("Socket set for peer {}", self.peer_id);
    }

    pub async fn set_interested(&self, interested: bool) {
        let mut flag = self.is_interested.write().await;
        *flag = interested;
        tracing::debug!("Set interested={} for peer {}", interested, self.peer_id);
    }

    pub async fn set_choking(&self, choking: bool) {
        let mut flag = self.is_choking.write().await;
        *flag = choking;
        tracing::debug!("Set choking={} for peer {}", choking, self.peer_id);
    }

    pub async fn send_interested(&self) -> Result<(), Box<dyn std::error::Error>> {
        let mut socket_guard = self.socket.write().await;
        if let Some(socket) = &mut *socket_guard {
            let msg = WireMessage::Interested;
            let encoded = msg.encode();
            socket.write_all(&encoded).await?;
            let mut interested = self.is_interested.write().await;
            *interested = true;
            tracing::info!("Sent Interested to peer {}", self.peer_id);
        }
        Ok(())
    }

    pub async fn send_request(
        &self,
        piece_index: u32,
        offset: u32,
        length: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut socket_guard = self.socket.write().await;
        if let Some(socket) = &mut *socket_guard {
            let msg = WireMessage::Request {
                piece_index,
                offset,
                length,
            };
            let encoded = msg.encode();
            socket.write_all(&encoded).await?;
            tracing::debug!(
                "Sent Request to peer {}: piece={}, offset={}, len={}",
                self.peer_id,
                piece_index,
                offset,
                length
            );
        }
        Ok(())
    }

    pub async fn handle_have(
        &self,
        piece_index: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        tracing::debug!("Peer {} has piece {}", self.peer_id, piece_index);
        Ok(())
    }

    pub async fn handle_piece(
        &self,
        piece_index: u32,
        offset: u32,
        data: Vec<u8>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut current = self.current_piece.write().await;
        if let Some(downloader) = &mut *current {
            if downloader.piece_index == piece_index as usize && downloader.offset == offset {
                downloader.add_data(data);
                tracing::debug!(
                    "Received piece data from {}: piece={}, total_bytes={}",
                    self.peer_id,
                    piece_index,
                    downloader.data.len()
                );
            }
        }
        Ok(())
    }

    pub async fn request_piece(
        &self,
        piece_index: usize,
        piece_length: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut current = self.current_piece.write().await;
        *current = Some(PieceDownloader::new(piece_index, 0, piece_length));

        self.send_request(piece_index as u32, 0, piece_length)
            .await?;
        Ok(())
    }

    pub async fn get_downloaded_piece(&self) -> Option<Vec<u8>> {
        let piece = self.current_piece.read().await;
        if let Some(downloader) = &*piece {
            if downloader.is_complete() {
                return Some(downloader.data.clone());
            }
        }
        None
    }
}

pub struct DataTransfer {
    pub download_manager: Arc<DownloadManager>,
    pub upload_manager: Arc<UploadManager>,
    pub peer_sessions: Arc<RwLock<std::collections::HashMap<String, PeerDownloadSession>>>,
}

impl DataTransfer {
    pub fn new(
        download_manager: Arc<DownloadManager>,
        upload_manager: Arc<UploadManager>,
    ) -> Self {
        Self {
            download_manager,
            upload_manager,
            peer_sessions: Arc::new(RwLock::new(std::collections::HashMap::new())),
        }
    }

    pub async fn add_peer_session(
        &self,
        peer_id: String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let session = PeerDownloadSession::new(peer_id.clone());
        let mut sessions = self.peer_sessions.write().await;
        sessions.insert(peer_id.clone(), session);
        tracing::info!("Added peer session for {}", peer_id);
        Ok(())
    }

    pub async fn get_peer_session(
        &self,
        peer_id: &str,
    ) -> Option<PeerDownloadSession> {
        let sessions = self.peer_sessions.read().await;
        sessions.get(peer_id).map(|s| PeerDownloadSession {
            peer_id: s.peer_id.clone(),
            socket: Arc::clone(&s.socket),
            buffer: Arc::clone(&s.buffer),
            current_piece: Arc::clone(&s.current_piece),
            is_interested: Arc::clone(&s.is_interested),
            is_choking: Arc::clone(&s.is_choking),
            remote_interested: Arc::clone(&s.remote_interested),
            remote_choking: Arc::clone(&s.remote_choking),
        })
    }

    pub async fn remove_peer_session(&self, peer_id: &str) -> bool {
        let mut sessions = self.peer_sessions.write().await;
        sessions.remove(peer_id).is_some()
    }

    pub async fn download_piece(
        &self,
        peer_id: &str,
        piece_index: usize,
    ) -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
        if let Some(session) = self.get_peer_session(peer_id).await {
            let piece_length = self.download_manager.piece_length;
            session.request_piece(piece_index, piece_length).await?;

            // Wait for piece to complete (with timeout)
            let timeout = std::time::Duration::from_secs(30);
            let start = std::time::Instant::now();
            loop {
                if let Some(data) = session.get_downloaded_piece().await {
                    self.download_manager
                        .complete_piece(piece_index, data.len() as u64, vec![])
                        .await?;
                    return Ok(Some(data));
                }

                if start.elapsed() > timeout {
                    tracing::warn!("Timeout downloading piece {} from {}", piece_index, peer_id);
                    self.download_manager.fail_piece(piece_index).await?;
                    return Ok(None);
                }

                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
        Ok(None)
    }

    pub async fn get_active_peer_count(&self) -> usize {
        let sessions = self.peer_sessions.read().await;
        sessions.len()
    }

    pub async fn get_transfer_stats(
        &self,
    ) -> (u64, u64, usize) {
        let progress = self.download_manager.get_progress().await;
        let uploaded = self.upload_manager.get_total_uploaded().await;
        let active_peers = self.get_active_peer_count().await;

        (progress.downloaded_bytes, uploaded, active_peers)
    }
}

impl Clone for PeerDownloadSession {
    fn clone(&self) -> Self {
        Self {
            peer_id: self.peer_id.clone(),
            socket: Arc::clone(&self.socket),
            buffer: Arc::clone(&self.buffer),
            current_piece: Arc::clone(&self.current_piece),
            is_interested: Arc::clone(&self.is_interested),
            is_choking: Arc::clone(&self.is_choking),
            remote_interested: Arc::clone(&self.remote_interested),
            remote_choking: Arc::clone(&self.remote_choking),
        }
    }
}
