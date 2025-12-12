use serde::{Deserialize, Serialize};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::RwLock;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PeerMessage {
    /// Handshake: peer_id, info_hash
    Handshake {
        peer_id: String,
        info_hash: String,
    },
    /// Bitfield: pieces the peer has
    Bitfield(Vec<u8>),
    /// Have: peer has this piece
    Have { piece_index: usize },
    /// Request: request a piece
    Request {
        piece_index: usize,
        offset: u32,
        length: u32,
    },
    /// Piece data
    Piece {
        piece_index: usize,
        offset: u32,
        data: Vec<u8>,
    },
    /// Keep alive
    KeepAlive,
    /// Interested in downloading
    Interested,
    /// Not interested
    NotInterested,
    /// Choke (stop sending)
    Choke,
    /// Unchoke (resume sending)
    Unchoke,
}

#[derive(Debug)]
pub struct PeerConnection {
    pub peer_id: String,
    pub address: SocketAddr,
    pub interested: bool,
    pub choking: bool,
    pub remote_interested: bool,
    pub remote_choking: bool,
    pub pieces: Vec<bool>,
}

impl Clone for PeerConnection {
    fn clone(&self) -> Self {
        Self {
            peer_id: self.peer_id.clone(),
            address: self.address,
            interested: self.interested,
            choking: self.choking,
            remote_interested: self.remote_interested,
            remote_choking: self.remote_choking,
            pieces: self.pieces.clone(),
        }
    }
}

pub struct PeerManager {
    connections: Arc<RwLock<HashMap<String, PeerConnection>>>,
    listen_addr: SocketAddr,
    local_peer_id: String,
}

impl PeerManager {
    pub fn new(listen_addr: SocketAddr, local_peer_id: String) -> Self {
        Self {
            connections: Arc::new(RwLock::new(HashMap::new())),
            listen_addr,
            local_peer_id,
        }
    }

    pub async fn start_listening(&self) -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind(self.listen_addr)?;
        tracing::info!("Listening for peer connections on {}", self.listen_addr);

        let connections = Arc::clone(&self.connections);
        let peer_id = self.local_peer_id.clone();

        tokio::spawn(async move {
            let listener = tokio::net::TcpListener::from_std(listener)
                .expect("Failed to convert TcpListener");
            
            loop {
                match listener.accept().await {
                    Ok((socket, addr)) => {
                        tracing::info!("New peer connection from {}", addr);
                        let connections_clone = Arc::clone(&connections);
                        let peer_id_clone = peer_id.clone();

                        tokio::spawn(async move {
                            if let Err(e) = Self::handle_peer(
                                socket,
                                addr,
                                connections_clone,
                                peer_id_clone,
                            )
                            .await
                            {
                                tracing::error!("Error handling peer {}: {}", addr, e);
                            }
                        });
                    }
                    Err(e) => {
                        tracing::error!("Error accepting connection: {}", e);
                    }
                }
            }
        });

        Ok(())
    }

    async fn handle_peer(
        mut socket: tokio::net::TcpStream,
        addr: SocketAddr,
        connections: Arc<RwLock<HashMap<String, PeerConnection>>>,
        local_peer_id: String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut buffer = vec![0; 4096];

        // Read handshake
        let n = socket.read(&mut buffer).await?;
        if n == 0 {
            return Ok(());
        }

        // Parse message (simplified - just extract peer_id)
        let message = String::from_utf8_lossy(&buffer[..n]);
        tracing::debug!("Received from {}: {}", addr, message);

        // Create peer connection
        let peer_connection = PeerConnection {
            peer_id: format!("peer-{}", addr.port()),
            address: addr,
            interested: false,
            choking: true,
            remote_interested: false,
            remote_choking: true,
            pieces: vec![],
        };

        // Store connection
        {
            let mut conns = connections.write().await;
            conns.insert(peer_connection.peer_id.clone(), peer_connection);
        }

        // Send response
        let response = format!(
            "KABAGI/1.0\nPeer-ID: {}\nHost: {}\n\n",
            local_peer_id, addr
        );
        socket.write_all(response.as_bytes()).await?;

        // Keep connection alive
        loop {
            match socket.read(&mut buffer).await {
                Ok(0) => {
                    tracing::info!("Peer {} disconnected", addr);
                    let mut conns = connections.write().await;
                    conns.retain(|_, p| p.address != addr);
                    break;
                }
                Ok(n) => {
                    tracing::debug!("Received {} bytes from {}", n, addr);
                }
                Err(e) => {
                    tracing::error!("Error reading from peer {}: {}", addr, e);
                    break;
                }
            }
        }

        Ok(())
    }

    pub async fn connect_to_peer(
        &self,
        addr: SocketAddr,
        peer_id: String,
    ) -> Result<(), Box<dyn std::error::Error>> {
        tracing::info!("Connecting to peer {} at {}", peer_id, addr);

        let mut socket = tokio::net::TcpStream::connect(addr).await?;

        // Send handshake
        let handshake = format!(
            "KABAGI/1.0\nPeer-ID: {}\nHost: {}\n\n",
            self.local_peer_id, addr
        );
        socket.write_all(handshake.as_bytes()).await?;

        // Read response
        let mut buffer = vec![0; 1024];
        let n = socket.read(&mut buffer).await?;
        let response = String::from_utf8_lossy(&buffer[..n]);
        tracing::debug!("Handshake response from {}: {}", addr, response);

        // Store connection
        let peer_connection = PeerConnection {
            peer_id: peer_id.clone(),
            address: addr,
            interested: false,
            choking: true,
            remote_interested: false,
            remote_choking: true,
            pieces: vec![],
        };

        let mut conns = self.connections.write().await;
        conns.insert(peer_id, peer_connection);

        tracing::info!("Successfully connected to peer at {}", addr);
        Ok(())
    }

    pub async fn get_connections(&self) -> Vec<PeerConnection> {
        let conns = self.connections.read().await;
        conns.values().cloned().collect()
    }

    pub async fn get_peer(&self, peer_id: &str) -> Option<PeerConnection> {
        let conns = self.connections.read().await;
        conns.get(peer_id).cloned()
    }

    pub async fn disconnect_peer(&self, peer_id: &str) -> bool {
        let mut conns = self.connections.write().await;
        conns.remove(peer_id).is_some()
    }

    pub async fn broadcast_message(
        &self,
        message: &str,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let conns = self.connections.read().await;
        let count = conns.len();

        for peer in conns.values() {
            tracing::debug!("Broadcasting to peer {} at {}", peer.peer_id, peer.address);
        }

        Ok(count)
    }
}
