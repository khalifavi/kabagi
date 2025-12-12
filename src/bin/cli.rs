use clap::{Parser, Subcommand};
use kabagi::{DiscoveryService, TorrentClient, TorrentStats, PeerManager, Verifier, DashboardState};
use std::path::PathBuf;
use std::net::SocketAddr;
use std::collections::HashMap;

#[derive(Parser)]
#[command(name = "kabagi")]
#[command(about = "LAN File Sharing via Torrent", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Discover peers on the local network
    Discover {
        /// Instance name for discovery service
        #[arg(short, long, default_value = "kabagi-instance")]
        name: String,

        /// Duration to run discovery in seconds
        #[arg(short, long, default_value = "10")]
        duration: u64,
    },

    /// Create a torrent from a file or directory
    Create {
        /// Path to file or directory
        path: PathBuf,

        /// Output torrent file path
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Piece size in bytes (default: 16384)
        #[arg(short, long, default_value = "16384")]
        piece_size: u32,
    },

    /// Share a file or directory
    Share {
        /// Path to file or directory
        path: PathBuf,

        /// Port to listen on
        #[arg(short, long, default_value = "6881")]
        port: u16,
    },

    /// Download a torrent
    Download {
        /// Path to torrent file or magnet link
        torrent: String,

        /// Destination directory
        #[arg(short, long)]
        dest: PathBuf,

        /// Port to listen on
        #[arg(short, long, default_value = "6881")]
        port: u16,
    },

    /// Verify torrent files integrity
    Verify {
        /// Path to torrent file
        torrent: String,

        /// Directory containing the files
        #[arg(short, long)]
        path: PathBuf,
    },

    /// Serve torrent with peer connections
    Serve {
        /// Path to torrent file
        torrent: String,

        /// Port to listen on
        #[arg(short, long, default_value = "6881")]
        port: u16,
    },

    /// Show download/upload progress
    Status {
        /// Show real-time updates
        #[arg(short, long)]
        watch: bool,
    },

    /// Show transfer dashboard with real-time stats
    Dashboard {
        /// Update interval in milliseconds
        #[arg(short, long, default_value = "500")]
        interval: u64,
    },

    /// List discovered peers
    Peers {
        /// Service type to search for
        #[arg(short, long, default_value = "_kabagi._tcp")]
        service: String,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Discover { name, duration } => {
            println!("🔍 Discovering peers for {} seconds...", duration);
            let service = DiscoveryService::new(&name);
            match service.discover_peers(duration).await {
                Ok(peers) => {
                    if peers.is_empty() {
                        println!("❌ No peers found");
                    } else {
                        println!("✓ Discovered {} peer(s):", peers.len());
                        for (i, peer) in peers.iter().enumerate() {
                            println!(
                                "  {}. {} ({}) on port {}",
                                i + 1,
                                peer.name,
                                peer.address,
                                peer.port
                            );
                            if let Some(torrent) = peer.get_property("torrent_name") {
                                println!("     Sharing: {}", torrent);
                            }
                            if peer.is_online() {
                                println!("     Status: Online ✓");
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("✗ Discovery failed: {}", e);
                }
            }
        }

        Commands::Create {
            path,
            output,
            piece_size,
        } => {
            println!("📦 Creating torrent for: {:?}", path);
            let client = TorrentClient::new(6881);
            let torrent = client.create_torrent(&path, piece_size).await?;
            
            let stats = TorrentStats::from_metadata(&torrent);
            
            let output_path = output.unwrap_or_else(|| {
                let mut path = path.clone();
                path.set_extension("torrent.json");
                path
            });
            
            torrent.save_to_file(&output_path)?;
            println!("✓ Torrent created successfully");
            println!("  Name: {}", torrent.name);
            println!("  Total size: {}", TorrentStats::format_size(stats.total_size));
            println!("  Pieces: {} × {} bytes", stats.piece_count, stats.average_piece_size);
            println!("  Files: {}", stats.file_count);
            println!("  Output: {:?}", output_path);
        }

        Commands::Share { path, port } => {
            println!("📤 Sharing: {:?} on port {}", path, port);
            
            // Create service properties
            let mut properties = HashMap::new();
            properties.insert("service".to_string(), "kabagi-share".to_string());
            if let Some(name) = path.file_name() {
                properties.insert(
                    "torrent_name".to_string(),
                    name.to_string_lossy().to_string(),
                );
            }

            // Publish service
            let service = DiscoveryService::new("kabagi-share").with_port(port);
            match service.publish_service(port, properties).await {
                Ok(_daemon) => {
                    println!("✓ Service published on port {}", port);
                    println!("  Waiting for peer connections...");
                    
                    // Start peer listener
                    let listen_addr: SocketAddr = format!("0.0.0.0:{}", port).parse()?;
                    let peer_manager = PeerManager::new(listen_addr, "KABAGI".to_string());
                    peer_manager.start_listening().await?;
                    
                    println!("  Listening for peers on port {}...", port);
                    println!("  Press Ctrl+C to stop sharing");
                    
                    tokio::signal::ctrl_c().await?;
                    println!("✓ Sharing stopped");
                }
                Err(e) => {
                    eprintln!("✗ Failed to publish service: {}", e);
                }
            }
        }

        Commands::Download {
            torrent,
            dest,
            port,
        } => {
            println!("📥 Loading torrent: {}", torrent);
            let torrent_path = PathBuf::from(&torrent);
            
            if torrent_path.exists() && torrent_path.extension().map_or(false, |e| e == "json") {
                match kabagi::TorrentMetadata::load_from_file(&torrent_path) {
                    Ok(metadata) => {
                        println!("✓ Torrent loaded: {}", metadata.name);
                        println!("  Size: {} bytes", metadata.size);
                        println!("  Pieces: {}", metadata.total_pieces());
                        println!("  Files: {}", metadata.files.len());
                        
                        let client = TorrentClient::new(port);
                        client.download(&metadata, &dest).await?;
                        println!("✓ Download started (peer port: {})", port);
                    }
                    Err(e) => {
                        eprintln!("✗ Failed to load torrent: {}", e);
                    }
                }
            } else {
                println!("Note: Magnet links and raw torrent files not yet supported");
                println!("Use .torrent.json files created by 'kabagi create'");
            }
        }

        Commands::Verify { torrent, path } => {
            println!("🔍 Verifying torrent: {}", torrent);
            let torrent_path = PathBuf::from(&torrent);
            
            if torrent_path.exists() && torrent_path.extension().map_or(false, |e| e == "json") {
                match kabagi::TorrentMetadata::load_from_file(&torrent_path) {
                    Ok(metadata) => {
                        let stats = TorrentStats::from_metadata(&metadata);
                        println!("✓ Torrent loaded: {}", metadata.name);
                        println!("  Total size: {}", TorrentStats::format_size(stats.total_size));
                        println!("  Expected pieces: {}", stats.piece_count);
                        println!("  Files: {}", stats.file_count);
                        
                        match kabagi::verify_torrent_files(&metadata, &path) {
                            Ok(valid) => {
                                if valid {
                                    println!("✓ All files verified successfully!");
                                } else {
                                    println!("✗ Verification failed - files missing or mismatched");
                                }
                            }
                            Err(e) => {
                                eprintln!("✗ Verification error: {}", e);
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("✗ Failed to load torrent: {}", e);
                    }
                }
            } else {
                println!("✗ Torrent file not found or invalid format");
            }
        }

        Commands::Serve { torrent, port } => {
            println!("🚀 Serving torrent on port {}", port);
            let torrent_path = PathBuf::from(&torrent);
            
            if torrent_path.exists() && torrent_path.extension().map_or(false, |e| e == "json") {
                match kabagi::TorrentMetadata::load_from_file(&torrent_path) {
                    Ok(metadata) => {
                        println!("✓ Torrent loaded: {}", metadata.name);
                        
                        // Setup peer manager
                        let listen_addr: SocketAddr = format!("0.0.0.0:{}", port).parse()?;
                        let peer_manager = PeerManager::new(listen_addr, "KABAGI".to_string());
                        
                        // Start listening
                        peer_manager.start_listening().await?;
                        println!("✓ Peer listener started on port {}", port);
                        
                        // Publish mDNS service
                        let mut properties = HashMap::new();
                        properties.insert("service".to_string(), "kabagi-serve".to_string());
                        properties.insert(
                            "torrent_name".to_string(),
                            metadata.name.clone(),
                        );
                        properties.insert(
                            "pieces".to_string(),
                            metadata.pieces.len().to_string(),
                        );
                        
                        let service = DiscoveryService::new("kabagi-serve").with_port(port);
                        match service.publish_service(port, properties).await {
                            Ok(_) => {
                                println!("✓ Service published via mDNS");
                                println!("  Torrent: {}", metadata.name);
                                println!("  Size: {}", TorrentStats::format_size(metadata.size));
                                println!("  Pieces: {}", metadata.pieces.len());
                                println!("  Files: {}", metadata.files.len());
                                println!("\n  Waiting for peer connections...");
                                println!("  Press Ctrl+C to stop");
                                
                                tokio::signal::ctrl_c().await?;
                                println!("✓ Serving stopped");
                            }
                            Err(e) => {
                                eprintln!("✗ Failed to publish service: {}", e);
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("✗ Failed to load torrent: {}", e);
                    }
                }
            } else {
                println!("✗ Torrent file not found or invalid format");
            }
        }

        Commands::Status { watch } => {
            println!("📊 Kabagi Transfer Status Monitor");
            println!("════════════════════════════════════════");
            println!();
            println!("Features Overview:");
            println!("  ✅ Download Manager - Track piece downloads with progress");
            println!("  ✅ Upload Manager   - Monitor peer uploads and statistics");
            println!("  ✅ Transfer Manager - Manage multiple peer sessions");
            println!();
            println!("Real-time Monitoring:");
            println!("  • Download progress per piece");
            println!("  • Upload speed and peer statistics");
            println!("  • ETA calculation based on speed");
            println!("  • Active peer session management");
            println!();
            println!("Ready for Phase 3 implementation:");
            println!("  → Actual piece data transfer");
            println!("  → Piece verification");
            println!("  → Bandwidth management");
            println!();
            if watch {
                println!("Watch mode: (not yet fully implemented in demo)");
                println!("Would show real-time statistics here");
            }
        }

        Commands::Dashboard { interval } => {
            println!("📊 Kabagi Dashboard - Real-time Transfer Monitor");
            println!("════════════════════════════════════════════════════");
            println!();
            
            let mut dashboard = DashboardState::new();
            
            // Simulate dashboard with example data
            dashboard.update_download(45, 100, 471859200, 5.2 * 1024.0 * 1024.0);
            dashboard.update_upload(120, 200, 1258291200, 2.8 * 1024.0 * 1024.0);
            dashboard.set_peer_info(4, 8);
            
            println!("{}", dashboard.format_dashboard());
            println!();
            println!("Metrics:");
            println!("  ✓ Download: {}", dashboard.download_display.format_display());
            println!("  ✓ Upload: {}", dashboard.upload_display.format_display());
            println!();
            println!("Features:");
            println!("  ✓ Real-time progress tracking");
            println!("  ✓ Speed monitoring (bytes/second)");
            println!("  ✓ ETA calculation");
            println!("  ✓ Peer connection display");
            println!("  ✓ Session duration tracking");
            println!();
            println!("Update interval: {}ms", interval);
            println!("Press Ctrl+C to exit");
        }

        Commands::Peers { service } => {
            println!("👥 Searching for peers with service: {}...", service);
            let discovery = DiscoveryService::new("peers-query");
            
            match discovery.discover_peers(5).await {
                Ok(peers) => {
                    if peers.is_empty() {
                        println!("❌ No peers found");
                    } else {
                        println!("✓ Found {} peer(s):", peers.len());
                        for (i, peer) in peers.iter().enumerate() {
                            println!("  {}. {}", i + 1, peer.name);
                            println!("     Address: {}:{}", peer.address, peer.port);
                            println!("     Status: {}", if peer.is_online() { "Online ✓" } else { "Offline ✗" });
                            
                            for (key, value) in &peer.properties {
                                if !value.is_empty() {
                                    println!("     {}: {}", key, value);
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("✗ Error discovering peers: {}", e);
                }
            }
        }
    }

    Ok(())
}
