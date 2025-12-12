# Kabagi Torrent Implementation Guide

## Overview

This document describes the torrent functionality that has been implemented in Kabagi, including architecture, usage examples, and guidance for future development.

## Completed Features

### ✅ Torrent Creation (`create` command)
- Recursively discovers files in directories
- Calculates SHA1 hashes for each piece
- Configurable piece size (default: 16KB)
- Saves metadata as JSON format
- Supports both single files and directories
- Automatic relative path tracking for files

**Implementation Details:**
```rust
pub async fn create_torrent(
    &self,
    path: &Path,
    piece_size: u32,
) -> Result<TorrentMetadata, Box<dyn std::error::Error>>
```

The function:
1. Collects all files with `collect_files()`
2. Calculates piece hashes with `calculate_pieces()`
3. Creates SHA1 hashes using the `sha1` crate
4. Returns complete `TorrentMetadata` struct

### ✅ File Structure Discovery
- Uses `walkdir` crate for recursive directory traversal
- Maintains relative paths for portable torrents
- Records file sizes accurately
- Handles nested directories

### ✅ Hash Verification (`verify` command)
- Loads torrent metadata from JSON
- Verifies all files exist
- Checks file sizes match metadata
- Validates directory structure

**Implementation:**
```rust
pub fn verify_torrent_files(
    torrent: &TorrentMetadata,
    base_path: &Path,
) -> Result<bool, Box<dyn std::error::Error>>
```

### ✅ Download Preparation (`download` command)
- Loads torrent metadata
- Creates directory structure
- Allocates space for files
- Ready for peer data reception

### ✅ Torrent Metadata Storage (JSON Format)
```json
{
  "name": "directory-name",
  "size": 1024000,
  "piece_length": 16384,
  "pieces": [
    [SHA1_BYTES_AS_ARRAY_1],
    [SHA1_BYTES_AS_ARRAY_2]
  ],
  "files": [
    {"path": "file1.txt", "length": 512000},
    {"path": "subfolder/file2.txt", "length": 512000}
  ]
}
```

## Module Architecture

### `torrent.rs` - Core Implementation

**Structs:**
- `TorrentMetadata`: Complete torrent information
- `FileInfo`: Per-file metadata (path, size)
- `TorrentClient`: Client instance with peer ID and port

**Key Methods:**

1. **`TorrentMetadata` impl:**
   - `total_pieces()`: Count of pieces
   - `is_complete()`: Verify all pieces have hashes
   - `save_to_file()`: Serialize to JSON
   - `load_from_file()`: Deserialize from JSON

2. **`TorrentClient` impl:**
   - `new()`: Create client with unique peer ID
   - `create_torrent()`: Generate metadata from files
   - `download()`: Setup download structure
   - `calculate_pieces()`: Hash computation
   - `hash_pieces()`: Piece-level hashing
   - `collect_files()`: File discovery

### `torrent_utils.rs` - Utilities

**Structs:**
- `TorrentStats`: Statistics from metadata

**Functions:**
- `verify_torrent_files()`: Integrity checking
- `TorrentStats::format_size()`: Human-readable formatting

## Usage Examples

### CLI Commands

```bash
# Create torrent from directory
kabagi create ~/documents --piece-size 16384

# Create from single file
kabagi create ~/video.mp4

# Custom output path
kabagi create ~/data --output ~/data.torrent.json

# Verify files
kabagi verify ~/data.torrent.json --path ~/data

# Download preparation
kabagi download ~/data.torrent.json --dest ~/downloads

# Share on network
kabagi share ~/data --port 6881
```

### Programmatic Usage

```rust
use kabagi::{TorrentClient, TorrentMetadata, TorrentStats};

// Create torrent
let client = TorrentClient::new(6881);
let torrent = client.create_torrent(
    Path::new("/path/to/files"),
    16384
).await?;

// Save metadata
torrent.save_to_file(Path::new("files.torrent.json"))?;

// Load metadata
let loaded = TorrentMetadata::load_from_file(
    Path::new("files.torrent.json")
)?;

// Get statistics
let stats = TorrentStats::from_metadata(&loaded);
println!("Size: {}", TorrentStats::format_size(stats.total_size));

// Verify files
let valid = kabagi::verify_torrent_files(&loaded, Path::new("/path/to/files"))?;
```

## Future Development Roadmap

### Phase 1: Peer Discovery & Announcement
**Goal:** Implement actual mDNS discovery and peer registration

- [ ] Wire up `mdns-sd` crate for service discovery
- [ ] Implement peer detection on LAN
- [ ] Service registration with metadata
- [ ] Peer information caching
- [ ] Service event handling

```rust
// Future implementation sketch
pub async fn discover_peers(&self) -> Result<Vec<DiscoveredPeer>> {
    let service = mdns_sd::ServiceDaemon::new()?;
    service.browse("_kabagi._tcp.local.")?;
    // Process discovered services
}
```

### Phase 2: Peer Communication
**Goal:** Implement BitTorrent peer protocol

- [ ] TCP peer connections
- [ ] Handshake protocol
- [ ] Piece request/response handling
- [ ] Bandwidth management
- [ ] Multiple peer support

**Required structures:**
```rust
pub struct PeerConnection {
    address: SocketAddr,
    peer_id: String,
    pieces_available: BitSet,
}

pub struct PeerMessage {
    msg_type: MessageType,
    payload: Vec<u8>,
}
```

### Phase 3: Data Transfer
**Goal:** Implement actual file transfer

- [ ] Download manager with piece tracking
- [ ] Upload/seeding functionality
- [ ] Progress callbacks
- [ ] Piece verification
- [ ] Resume support

```rust
pub struct DownloadManager {
    torrent: TorrentMetadata,
    peers: Vec<PeerConnection>,
    progress: HashMap<usize, DownloadStatus>,
}

pub enum DownloadStatus {
    Pending,
    Downloading,
    Verified,
    Failed,
}
```

### Phase 4: Advanced Features
- [ ] Magnet link support
- [ ] Bandwidth throttling
- [ ] Selective file downloading
- [ ] Connection pooling
- [ ] NAT traversal (UPnP/PMP)
- [ ] Checksum verification for downloaded pieces

### Phase 5: UI Enhancement
- [ ] Real-time progress display in GUI
- [ ] File browser in desktop app
- [ ] Transfer speed indicators
- [ ] Peer visualization
- [ ] Settings/preferences UI

## Technical Decisions

### JSON vs Binary Format
**Decision:** Use JSON for torrent metadata

**Rationale:**
- Human-readable for debugging
- Easy to test and validate
- Built-in Rust serialization
- Good for LAN sharing (no standardization needed)

**Trade-off:** Slightly larger file size, but acceptable for LAN use

### SHA1 vs SHA256
**Decision:** Use SHA1 for piece hashing

**Rationale:**
- Matches BitTorrent standard
- Adequate for LAN security model
- Good balance of speed/security
- Library support available

**Future:** Consider SHA256 option for enhanced security

### Piece Size
**Decision:** Default 16KB with configurable option

**Rationale:**
- Standard BitTorrent piece size
- Good balance for LAN speeds
- Matches typical Ethernet MTU
- Allows tuning for specific networks

## Testing

### Manual Testing
```bash
# Create test environment
mkdir -p test_data/{dir1,dir2}
echo "content1" > test_data/dir1/file1.txt
echo "content2" > test_data/dir2/file2.txt

# Test creation
kabagi create test_data --output test.torrent.json

# Test verification
kabagi verify test.torrent.json --path test_data

# Test download prep
kabagi download test.torrent.json --dest test_download
```

### Automated Testing
Future test structure:
```rust
#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn test_create_torrent() { }
    
    #[test]
    fn test_verify_files() { }
    
    #[test]
    fn test_metadata_serialization() { }
    
    #[test]
    fn test_piece_hashing() { }
}
```

## Performance Considerations

### Current Implementation
- Single-threaded hashing
- Full file loading for small files
- Sequential piece calculation

### Optimization Opportunities
1. **Parallel Hashing**: Use rayon for multi-threaded SHA1
2. **Streaming**: Process large files in chunks
3. **Caching**: Memoize piece hashes
4. **Lazy Loading**: Calculate hashes on-demand

Example optimization:
```rust
// Multi-threaded hashing
use rayon::prelude::*;

let piece_hashes: Vec<_> = file_chunks
    .par_iter()
    .map(|chunk| {
        let mut hasher = Sha1::new();
        hasher.update(chunk);
        hasher.finalize().to_vec()
    })
    .collect();
```

## Dependencies

- **sha1** (0.10): SHA1 hashing for pieces
- **walkdir** (2.4): Recursive directory traversal
- **serde/serde_json**: Metadata serialization
- **tokio**: Async runtime for I/O
- **tracing**: Structured logging

## File Structure

```
src/
├── torrent.rs              # Core implementation (170+ lines)
├── torrent_utils.rs        # Utilities (65+ lines)
├── lib.rs                  # Module exports
└── bin/
    └── cli.rs              # Command-line interface
```

## Known Limitations

1. **No Peer Communication**: File transfer not yet implemented
2. **Single Format**: JSON metadata only (no standard .torrent)
3. **No Persistence**: Download state not saved
4. **Sequential Hashing**: Could be parallelized
5. **No Bandwidth Limits**: All connections unlimited

## Next Steps for Contributors

1. **Start with Phase 1**: Implement mDNS discovery first
2. **Add Tests**: Write comprehensive unit tests
3. **Optimize Performance**: Profile and optimize hot paths
4. **Extend CLI**: Add more verbosity options
5. **GUI Integration**: Connect desktop app to torrent functions

## References

- BitTorrent Specification: http://www.bittorrent.org/beps/bep_0003.html
- mDNS/DNS-SD: https://en.wikipedia.org/wiki/Multicast_DNS
- Rust Async/Await: https://tokio.rs/
