use bytes::{BufMut, BytesMut};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// BitTorrent wire protocol message types
#[derive(Debug, Clone, PartialEq)]
pub enum WireMessage {
    /// Keep alive - no payload
    KeepAlive,
    /// Choke: sender cannot upload
    Choke,
    /// Unchoke: sender can upload
    Unchoke,
    /// Interested: peer wants pieces
    Interested,
    /// Not interested: peer doesn't want pieces
    NotInterested,
    /// Have: peer has this piece
    Have { piece_index: u32 },
    /// Bitfield: peer's available pieces
    Bitfield(Vec<u8>),
    /// Request: request a block
    Request {
        piece_index: u32,
        offset: u32,
        length: u32,
    },
    /// Piece: send a block
    Piece {
        piece_index: u32,
        offset: u32,
        data: Vec<u8>,
    },
    /// Cancel: cancel a request
    Cancel {
        piece_index: u32,
        offset: u32,
        length: u32,
    },
}

impl WireMessage {
    /// Encode message to bytes
    pub fn encode(&self) -> Vec<u8> {
        match self {
            WireMessage::KeepAlive => {
                let mut buf = vec![0u8; 4];
                buf[0..4].copy_from_slice(&0u32.to_be_bytes());
                buf
            }
            WireMessage::Choke => Self::encode_simple(0),
            WireMessage::Unchoke => Self::encode_simple(1),
            WireMessage::Interested => Self::encode_simple(2),
            WireMessage::NotInterested => Self::encode_simple(3),
            WireMessage::Have { piece_index } => {
                let mut buf = vec![0u8; 9];
                buf[0..4].copy_from_slice(&5u32.to_be_bytes());
                buf[4] = 4;
                buf[5..9].copy_from_slice(&piece_index.to_be_bytes());
                buf
            }
            WireMessage::Bitfield(data) => {
                let len = 1 + data.len();
                let mut buf = vec![0u8; 4 + 1 + data.len()];
                buf[0..4].copy_from_slice(&(len as u32).to_be_bytes());
                buf[4] = 5;
                buf[5..].copy_from_slice(data);
                buf
            }
            WireMessage::Request {
                piece_index,
                offset,
                length,
            } => {
                let mut buf = vec![0u8; 17];
                buf[0..4].copy_from_slice(&13u32.to_be_bytes());
                buf[4] = 6;
                buf[5..9].copy_from_slice(&piece_index.to_be_bytes());
                buf[9..13].copy_from_slice(&offset.to_be_bytes());
                buf[13..17].copy_from_slice(&length.to_be_bytes());
                buf
            }
            WireMessage::Piece {
                piece_index,
                offset,
                data,
            } => {
                let len = 9 + data.len();
                let mut buf = vec![0u8; 4 + len];
                buf[0..4].copy_from_slice(&(len as u32).to_be_bytes());
                buf[4] = 7;
                buf[5..9].copy_from_slice(&piece_index.to_be_bytes());
                buf[9..13].copy_from_slice(&offset.to_be_bytes());
                buf[13..13 + data.len()].copy_from_slice(data);
                buf
            }
            WireMessage::Cancel {
                piece_index,
                offset,
                length,
            } => {
                let mut buf = vec![0u8; 17];
                buf[0..4].copy_from_slice(&13u32.to_be_bytes());
                buf[4] = 8;
                buf[5..9].copy_from_slice(&piece_index.to_be_bytes());
                buf[9..13].copy_from_slice(&offset.to_be_bytes());
                buf[13..17].copy_from_slice(&length.to_be_bytes());
                buf
            }
        }
    }

    fn encode_simple(msg_id: u8) -> Vec<u8> {
        vec![0, 0, 0, 1, msg_id]
    }

    /// Decode message from bytes
    pub fn decode(data: &[u8]) -> Result<Option<WireMessage>, Box<dyn std::error::Error>> {
        if data.len() < 4 {
            return Ok(None);
        }

        let len_bytes = [data[0], data[1], data[2], data[3]];
        let len = u32::from_be_bytes(len_bytes) as usize;

        if len == 0 {
            return Ok(Some(WireMessage::KeepAlive));
        }

        if data.len() < 4 + len {
            return Ok(None);
        }

        let msg_id = data[4];
        match msg_id {
            0 => Ok(Some(WireMessage::Choke)),
            1 => Ok(Some(WireMessage::Unchoke)),
            2 => Ok(Some(WireMessage::Interested)),
            3 => Ok(Some(WireMessage::NotInterested)),
            4 => {
                if len < 5 {
                    return Err("Invalid Have message".into());
                }
                let piece_index = u32::from_be_bytes([data[5], data[6], data[7], data[8]]);
                Ok(Some(WireMessage::Have { piece_index }))
            }
            5 => {
                let bitfield = data[5..4 + len].to_vec();
                Ok(Some(WireMessage::Bitfield(bitfield)))
            }
            6 => {
                if len < 13 {
                    return Err("Invalid Request message".into());
                }
                let piece_index = u32::from_be_bytes([data[5], data[6], data[7], data[8]]);
                let offset = u32::from_be_bytes([data[9], data[10], data[11], data[12]]);
                let length = u32::from_be_bytes([data[13], data[14], data[15], data[16]]);
                Ok(Some(WireMessage::Request {
                    piece_index,
                    offset,
                    length,
                }))
            }
            7 => {
                if len < 9 {
                    return Err("Invalid Piece message".into());
                }
                let piece_index = u32::from_be_bytes([data[5], data[6], data[7], data[8]]);
                let offset = u32::from_be_bytes([data[9], data[10], data[11], data[12]]);
                let payload_data = data[13..4 + len].to_vec();
                Ok(Some(WireMessage::Piece {
                    piece_index,
                    offset,
                    data: payload_data,
                }))
            }
            8 => {
                if len < 13 {
                    return Err("Invalid Cancel message".into());
                }
                let piece_index = u32::from_be_bytes([data[5], data[6], data[7], data[8]]);
                let offset = u32::from_be_bytes([data[9], data[10], data[11], data[12]]);
                let length = u32::from_be_bytes([data[13], data[14], data[15], data[16]]);
                Ok(Some(WireMessage::Cancel {
                    piece_index,
                    offset,
                    length,
                }))
            }
            _ => Err(format!("Unknown message type: {}", msg_id).into()),
        }
    }

    /// Get human-readable name
    pub fn name(&self) -> &str {
        match self {
            WireMessage::KeepAlive => "KeepAlive",
            WireMessage::Choke => "Choke",
            WireMessage::Unchoke => "Unchoke",
            WireMessage::Interested => "Interested",
            WireMessage::NotInterested => "NotInterested",
            WireMessage::Have { .. } => "Have",
            WireMessage::Bitfield(_) => "Bitfield",
            WireMessage::Request { .. } => "Request",
            WireMessage::Piece { .. } => "Piece",
            WireMessage::Cancel { .. } => "Cancel",
        }
    }
}

pub struct WireProtocol {
    #[allow(dead_code)]
    buffer: BytesMut,
}

impl WireProtocol {
    pub fn new() -> Self {
        Self {
            buffer: BytesMut::with_capacity(8192),
        }
    }

    /// Send message over connection
    pub async fn send_message(
        socket: &mut tokio::net::TcpStream,
        message: &WireMessage,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let encoded = message.encode();
        socket.write_all(&encoded).await?;
        tracing::debug!("Sent: {}", message.name());
        Ok(())
    }

    /// Receive message from connection
    pub async fn recv_message(
        socket: &mut tokio::net::TcpStream,
        buffer: &mut BytesMut,
    ) -> Result<Option<WireMessage>, Box<dyn std::error::Error>> {
        // Read more data from socket
        let mut temp_buf = [0u8; 4096];
        match socket.read(&mut temp_buf).await {
            Ok(0) => return Ok(None), // Connection closed
            Ok(n) => {
                buffer.put_slice(&temp_buf[..n]);
            }
            Err(e) => return Err(e.into()),
        }

        // Try to parse message from buffer
        match WireMessage::decode(&buffer[..]) {
            Ok(Some(msg)) => {
                // Calculate message length and remove from buffer
                let msg_len = if msg == WireMessage::KeepAlive {
                    4
                } else {
                    let len =
                        u32::from_be_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]) as usize;
                    4 + len
                };
                let _ = buffer.split_to(msg_len);
                tracing::debug!("Received: {}", msg.name());
                Ok(Some(msg))
            }
            Ok(None) => Ok(None), // Not enough data yet
            Err(e) => Err(e),
        }
    }
}

impl Default for WireProtocol {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_decode_keep_alive() {
        let msg = WireMessage::KeepAlive;
        let encoded = msg.encode();
        assert_eq!(encoded, vec![0, 0, 0, 0]);
    }

    #[test]
    fn test_encode_decode_choke() {
        let msg = WireMessage::Choke;
        let encoded = msg.encode();
        assert_eq!(encoded, vec![0, 0, 0, 1, 0]);
    }

    #[test]
    fn test_encode_decode_have() {
        let msg = WireMessage::Have { piece_index: 42 };
        let encoded = msg.encode();
        let decoded = WireMessage::decode(&encoded).unwrap().unwrap();
        assert_eq!(msg, decoded);
    }

    #[test]
    fn test_encode_decode_request() {
        let msg = WireMessage::Request {
            piece_index: 1,
            offset: 0,
            length: 16384,
        };
        let encoded = msg.encode();
        let decoded = WireMessage::decode(&encoded).unwrap().unwrap();
        assert_eq!(msg, decoded);
    }

    #[test]
    fn test_encode_decode_piece() {
        let data = vec![1, 2, 3, 4, 5];
        let msg = WireMessage::Piece {
            piece_index: 0,
            offset: 0,
            data: data.clone(),
        };
        let encoded = msg.encode();
        let decoded = WireMessage::decode(&encoded).unwrap().unwrap();
        if let WireMessage::Piece {
            piece_index,
            offset,
            data: decoded_data,
        } = decoded
        {
            assert_eq!(piece_index, 0);
            assert_eq!(offset, 0);
            assert_eq!(decoded_data, data);
        } else {
            panic!("Expected Piece message");
        }
    }

    #[test]
    fn test_encode_decode_bitfield() {
        let msg = WireMessage::Bitfield(vec![0b1010_0001, 0b0000_0011]);
        let encoded = msg.encode();
        let decoded = WireMessage::decode(&encoded).unwrap().unwrap();
        assert_eq!(msg, decoded);
    }

    #[test]
    fn test_decode_incomplete_returns_none() {
        let msg = WireMessage::Request {
            piece_index: 1,
            offset: 0,
            length: 16384,
        };
        let encoded = msg.encode();
        for truncated in 0..encoded.len() {
            assert_eq!(
                WireMessage::decode(&encoded[..truncated]).unwrap(),
                None,
                "truncated message of length {} should need more data",
                truncated
            );
        }
    }
}
