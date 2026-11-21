use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentMetadata {
    pub name: String,
    pub size: u64,
    pub piece_length: u32,
    pub pieces: Vec<Vec<u8>>,
    pub files: Vec<FileInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub path: PathBuf,
    pub length: u64,
}

#[derive(Debug, Clone)]
pub struct TorrentClient {
    pub peer_id: String,
    pub listen_port: u16,
}

impl TorrentMetadata {
    pub fn total_pieces(&self) -> usize {
        self.pieces.len()
    }

    pub fn is_complete(&self) -> bool {
        !self.pieces.is_empty() && self.pieces.iter().all(|p| !p.is_empty())
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        tracing::info!("Torrent metadata saved to: {:?}", path);
        Ok(())
    }

    pub fn load_from_file(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let json = fs::read_to_string(path)?;
        let metadata = serde_json::from_str(&json)?;
        tracing::info!("Torrent metadata loaded from: {:?}", path);
        Ok(metadata)
    }
}

impl TorrentClient {
    pub fn new(listen_port: u16) -> Self {
        let peer_id = format!(
            "KABAGI-{}",
            uuid::Uuid::new_v4().to_string()[..12].to_uppercase()
        );
        Self {
            peer_id,
            listen_port,
        }
    }

    pub async fn create_torrent(
        &self,
        path: &Path,
        piece_size: u32,
    ) -> Result<TorrentMetadata, Box<dyn std::error::Error>> {
        tracing::info!("Creating torrent metadata for: {:?}", path);

        let metadata = fs::metadata(path)?;
        let (files, total_size) = if metadata.is_dir() {
            self.collect_files(path)?
        } else {
            (
                vec![FileInfo {
                    path: path.file_name().unwrap_or_default().into(),
                    length: metadata.len(),
                }],
                metadata.len(),
            )
        };

        let pieces = self.calculate_pieces(path, piece_size).await?;

        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        let torrent = TorrentMetadata {
            name,
            size: total_size,
            piece_length: piece_size,
            pieces,
            files,
        };

        tracing::info!(
            "Torrent created: {} bytes in {} pieces",
            total_size,
            torrent.total_pieces()
        );
        Ok(torrent)
    }

    pub async fn download(
        &self,
        torrent: &TorrentMetadata,
        destination: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        tracing::info!("Starting download to: {:?}", destination);

        fs::create_dir_all(destination)?;

        for file_info in &torrent.files {
            let file_path = destination.join(&file_info.path);
            if let Some(parent) = file_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&file_path, vec![0u8; file_info.length as usize])?;
            tracing::info!("Created file placeholder: {:?}", file_path);
        }

        Ok(())
    }

    async fn calculate_pieces(
        &self,
        path: &Path,
        piece_size: u32,
    ) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
        let mut pieces = Vec::new();
        let piece_size = piece_size as usize;

        if path.is_file() {
            let content = fs::read(path)?;
            pieces.extend(self.hash_pieces(&content, piece_size)?);
        } else {
            for entry in WalkDir::new(path)
                .into_iter()
                .filter_map(Result::ok)
                .filter(|e| e.path().is_file())
            {
                let content = fs::read(entry.path())?;
                pieces.extend(self.hash_pieces(&content, piece_size)?);
            }
        }

        if pieces.is_empty() {
            pieces.push(Vec::new());
        }

        Ok(pieces)
    }

    fn hash_pieces(
        &self,
        content: &[u8],
        piece_size: usize,
    ) -> Result<Vec<Vec<u8>>, Box<dyn std::error::Error>> {
        let mut piece_hashes = Vec::new();

        for chunk in content.chunks(piece_size) {
            let mut hasher = Sha1::new();
            hasher.update(chunk);
            let hash = hasher.finalize().to_vec();
            piece_hashes.push(hash);
        }

        Ok(piece_hashes)
    }

    fn collect_files(
        &self,
        dir: &Path,
    ) -> Result<(Vec<FileInfo>, u64), Box<dyn std::error::Error>> {
        let mut files = Vec::new();
        let mut total_size = 0u64;

        for entry in WalkDir::new(dir)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.path().is_file())
        {
            let file_path = entry.path();
            let relative_path = file_path.strip_prefix(dir)?;
            let metadata = fs::metadata(file_path)?;
            let length = metadata.len();

            total_size += length;
            files.push(FileInfo {
                path: relative_path.to_path_buf(),
                length,
            });
        }

        Ok((files, total_size))
    }
}
