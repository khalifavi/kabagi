# Kabagi - LAN File Sharing via Torrent

A Rust-based application for peer-to-peer file sharing over local networks using mDNS/Bonjour discovery and BitTorrent protocol. Available as both CLI and a GPUI desktop app.

## Status

The torrent metadata layer (create/verify), the wire-protocol codec and the CLI
build and test cleanly. Actual piece transfer between peers is still being
implemented, so the live desktop engine reports transfers as unavailable rather
than showing invented progress. Use `--fixture` to preview the Transfers screen
with deterministic development data. See [docs/GUI.md](docs/GUI.md).

## Features

- **Dual Interface**: CLI for power users and a GPUI desktop app (`kabagi-gui`)
- **mDNS/Bonjour Discovery**: Automatic peer discovery on the local network using mdns-sd
- **BitTorrent Support**: Foundation for torrent-based file sharing
- **Async Runtime**: Built on Tokio for non-blocking operations
- **Peer ID Generation**: Unique identification for each client instance

## Project Structure

```
src/
├── lib.rs             # Shared library exports
├── discovery.rs       # mDNS service discovery and registration
├── torrent.rs         # BitTorrent metadata and client implementation
├── engine/            # UI-facing snapshot engine (live + fixture)
├── piece_geometry.rs  # Pure piece-map grid math (unit tested)
├── ui/                # GPUI shell, views and custom piece map
└── bin/
    ├── cli.rs         # CLI application
    └── gui.rs         # GPUI desktop application (feature = "gui")
```

## Dependencies

- **gpui-kit** (v0.10, optional): GPUI facade and styled components, enabled by the `gui` feature
- **tokio**: Async runtime with full features for networking
- **mdns-sd**: Pure Rust mDNS/DNS-SD implementation
- **clap**: Command-line argument parser with derive macros
- **serde/serde_json**: Serialization framework
- **uuid**: For generating unique peer IDs
- **tracing**: Structured logging
- **thiserror**: Error handling utilities

### Linux GUI prerequisites

GPUI needs X11 or Wayland plus a working font stack. The `gui` feature enables
`font-kit`, `x11`, `wayland` and runtime shaders.

```bash
sudo apt install libxcb1-dev libxkbcommon-dev libfontconfig1-dev
```

Without root, `.cargo/config.toml` makes fontconfig load dynamically and the
helper script links the X11 runtime libraries into a local directory:

```bash
eval "$(./scripts/linux-gui-deps.sh)"
cargo run --features gui --bin kabagi-gui
```

## Getting Started

### Prerequisites
- Rust 1.100+ (Edition 2024; GPUI `0.3.12` needs a current stable toolchain)

### Build

```bash
# Build the CLI (does not compile GPUI)
cargo build --release --bin kabagi

# Build the desktop GUI
cargo build --release --features gui --bin kabagi-gui
```

### Run

**CLI Application:**
```bash
cargo run --bin kabagi -- --help
cargo run --bin kabagi -- discover
cargo run --bin kabagi -- share --path /path/to/file --port 6881
```

**Desktop GUI:**
```bash
# Live shell; transfer data is labelled unavailable until the core lands.
cargo run --features gui --bin kabagi-gui

# Deterministic fixture data for the Transfers screen.
cargo run --features gui --bin kabagi-gui -- --fixture
```

## CLI Commands

### Discover Peers
```bash
kabagi discover [OPTIONS]
  -n, --name <NAME>          Instance name [default: kabagi-instance]
  -d, --duration <DURATION>  Discovery duration in seconds [default: 10]
```

### Create Torrent
```bash
kabagi create <PATH> [OPTIONS]
  -o, --output <OUTPUT>      Output torrent file path
  -p, --piece-size <SIZE>    Piece size in bytes [default: 16384]
```

### Share Files
```bash
kabagi share <PATH> [OPTIONS]
  -p, --port <PORT>          Listen port [default: 6881]
```

### Download Torrent
```bash
kabagi download <TORRENT> [OPTIONS]
  -d, --dest <DEST>          Destination directory
  -p, --port <PORT>          Listen port [default: 6881]
```

### List Peers
```bash
kabagi verify <TORRENT> [OPTIONS]
  -p, --path <PATH>          Directory containing files to verify
```

## Torrent Functionality

### Creating Torrents
```bash
# Create torrent from directory
kabagi create ~/documents --output ~/documents.torrent.json --piece-size 16384

# Create torrent from single file
kabagi create ~/videos/movie.mp4 --output movie.torrent.json
```

The torrent metadata is saved as JSON with SHA1 hashes of all pieces. Files are automatically discovered and catalogued with their relative paths and sizes.

**Output format:**
- `name`: Original file/directory name
- `size`: Total size in bytes
- `piece_length`: Size of each piece (default: 16384 bytes)
- `pieces`: Array of SHA1 hashes for each piece
- `files`: List of files with paths and sizes

### Downloading Files
```bash
# Download from a torrent file
kabagi download ~/torrent/file.torrent.json --dest ~/downloads --port 6881
```

The downloader:
1. Loads the torrent metadata
2. Creates directory structure
3. Reserves space for all files
4. Sets up peer connections (not yet implemented)

### Verifying Integrity
```bash
# Verify files match the torrent
kabagi verify ~/file.torrent.json --path ~/actual/files
```

Verification checks:
- ✓ All files present
- ✓ File sizes match metadata
- ✓ Directory structure intact

## Torrent Metadata Format (JSON)

```json
{
  "name": "my-files",
  "size": 1024000,
  "piece_length": 16384,
  "pieces": [
    [218, 19, 136, 220, ...],  // SHA1 hash as byte array
    [145, 67, 234, 156, ...]
  ],
  "files": [
    {
      "path": "folder/file1.txt",
      "length": 512000
    },
    {
      "path": "folder/file2.txt",
      "length": 512000
    }
  ]
}
```

## CLI Usage Examples

### Basic Workflow
```bash
# 1. Share files - create torrent
kabagi create ~/my-share --output ~/my-share.torrent.json

# 2. Share on network (discovery service)
kabagi share ~/my-share --port 6881

# 3. On another machine - verify and download
kabagi download ~/my-share.torrent.json --dest ~/received --port 6882
kabagi verify ~/my-share.torrent.json --path ~/received
```

### File Size Formatting
The CLI automatically formats file sizes:
- B (bytes)
- KB (kilobytes)
- MB (megabytes)
- GB (gigabytes)

## Architecture

### Shared Library (src/)
- **discovery.rs**: mDNS service handling
  - `DiscoveryService`: Service registration and discovery
  - `DiscoveredPeer`: Discovered peer information
  
- **torrent.rs**: BitTorrent implementation
  - `TorrentClient`: Main client with peer ID and listen port
  - `TorrentMetadata`: Torrent metadata structure
  - `FileInfo`: Individual file metadata
  - `create_torrent()`: Generate torrent from files
  - `download()`: Setup download structure
  - `calculate_pieces()`: Compute SHA1 hashes
  - `hash_pieces()`: Hash content by piece size
  - `collect_files()`: Discover files in directories

- **torrent_utils.rs**: Utility functions
  - `TorrentStats`: Metadata statistics
  - `verify_torrent_files()`: Integrity verification
  - `format_size()`: Human-readable file sizes

- **engine/**: UI-facing snapshot boundary
  - `Engine`: immutable snapshots in, commands out
  - `LiveEngine`: real adapter; transfer data is explicitly unavailable for now
  - `FixtureEngine`: deterministic `--fixture` data for UI development

- **piece_geometry.rs**: Pure piece-map grid math, unit tested without GPUI

### CLI Binary (src/bin/cli.rs)
- Subcommand-based interface using clap
- Commands: `discover`, `create`, `share`, `download`, `verify`, `peers`, `serve`, `status`, `dashboard`
- Full async support with tokio
- Structured logging with tracing

### Desktop Binary (src/bin/gui.rs, feature `gui`)
- GPUI + `gpui-kit` 0.10, dark-first
- Single window with sidebar: Peers, Library, Transfers, Settings
- Transfers screen with a custom `canvas` piece map, visible-row painting and hover inspection
- Keyboard navigation (`Ctrl+1..4`, `Space`)
- Peers, Library and Settings are honest placeholders for the next slices

## Next Steps

1. **Peers**: Wire real mDNS discovery into the live engine and the Peers table
2. **Library**: Create-share flow, hashing progress, torrent detail and verification
3. **Settings**: Persistence, port validation, bandwidth limits
4. **Peer Communication**: Implement the BitTorrent peer protocol
5. **Actual Data Transfer**: Transfer pieces between peers and feed real progress to the UI
6. **NAT Traversal**: UPnP/PMP for network traversal
7. **Advanced Features**:
   - Magnet link support
   - Resume partial downloads
   - Bandwidth throttling
   - Selective file downloading
8. **GUI Polish**: Light theme, command palette, accessibility, packaging

## License

TBD
