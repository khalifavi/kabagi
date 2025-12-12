use iced::{
    alignment, executor, widget::{column, container, row, progress_bar, text, button, scrollable, Space},
    Alignment, Application, Command, Element, Length, Settings, Theme,
};
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone)]
pub enum Message {
    StartDownload,
    UpdateProgress(f32),
    VerifyFiles,
    SelectPeer(String),
    UpdateStats(String),
    Tick,
}

pub struct KabagiApp {
    download_progress: f32,
    current_status: String,
    active_peers: Vec<String>,
    total_downloaded: u64,
    total_uploaded: u64,
    current_speed: f32,
    eta_seconds: u64,
}

impl Application for KabagiApp {
    type Message = Message;
    type Theme = Theme;
    type Executor = executor::Default;
    type Flags = ();

    fn new(_flags: Self::Flags) -> (Self, Command<Message>) {
        (
            KabagiApp {
                download_progress: 0.0,
                current_status: "Ready".to_string(),
                active_peers: Vec::new(),
                total_downloaded: 0,
                total_uploaded: 0,
                current_speed: 0.0,
                eta_seconds: 0,
            },
            Command::none(),
        )
    }

    fn title(&self) -> String {
        "Kabagi - LAN File Sharing".to_string()
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::StartDownload => {
                self.current_status = "Downloading...".to_string();
                self.download_progress = 0.0;
                Command::none()
            }
            Message::UpdateProgress(progress) => {
                self.download_progress = progress.clamp(0.0, 1.0);
                Command::none()
            }
            Message::VerifyFiles => {
                self.current_status = "Verifying files...".to_string();
                Command::none()
            }
            Message::SelectPeer(peer) => {
                self.current_status = format!("Connected to: {}", peer);
                Command::none()
            }
            Message::UpdateStats(stats) => {
                self.current_status = stats;
                Command::none()
            }
            Message::Tick => Command::none(),
        }
    }

    fn view(&self) -> Element<Message> {
        let header = text("📁 Kabagi - LAN File Sharing")
            .size(32);

        let progress_section = column![
            text("Download Progress").size(18),
            progress_bar(0.0..=1.0, self.download_progress)
                .height(Length::Fixed(20.0)),
            row![
                text(format!("{:.1}%", self.download_progress * 100.0)),
                Space::with_width(Length::Fill),
                text(format!("Speed: {:.2} MB/s", self.current_speed)),
                Space::with_width(Length::Fixed(20.0)),
                text(format!("ETA: {}m", self.eta_seconds / 60)),
            ]
            .width(Length::Fill)
            .align_items(Alignment::Center),
        ]
        .spacing(10)
        .padding(10);

        let status_section = column![
            text("Status").size(18),
            text(&self.current_status)
                .size(14),
        ]
        .spacing(5)
        .padding(10);

        let stats_section = column![
            text("Statistics").size(18),
            row![
                column![
                    text("Downloaded:"),
                    text(format!("{:.2} MB", self.total_downloaded as f64 / (1024.0 * 1024.0))),
                ],
                Space::with_width(Length::Fill),
                column![
                    text("Uploaded:"),
                    text(format!("{:.2} MB", self.total_uploaded as f64 / (1024.0 * 1024.0))),
                ],
            ]
            .width(Length::Fill),
        ]
        .spacing(5)
        .padding(10);

        let peers_section = column![
            text("Active Peers").size(18),
            text(format!("{} peers connected", self.active_peers.len()))
                .size(14),
        ]
        .spacing(5)
        .padding(10);

        let buttons = row![
            button("Start Download")
                .on_press(Message::StartDownload),
            button("Verify Files")
                .on_press(Message::VerifyFiles),
            Space::with_width(Length::Fill),
        ]
        .spacing(10);

        let content = column![
            header,
            progress_section,
            status_section,
            stats_section,
            peers_section,
            buttons,
        ]
        .spacing(20)
        .padding(20);

        container(scrollable(content))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x()
            .into()
    }
}

pub async fn run_gui() -> iced::Result {
    KabagiApp::run(Settings::default())
}

#[derive(Debug, Clone)]
pub struct ProgressDisplay {
    pub title: String,
    pub completed: usize,
    pub total: usize,
    pub current_speed: f64,
    pub eta_seconds: u64,
    pub downloaded_bytes: u64,
}

impl ProgressDisplay {
    pub fn new(title: String, total: usize) -> Self {
        Self {
            title,
            completed: 0,
            total,
            current_speed: 0.0,
            eta_seconds: 0,
            downloaded_bytes: 0,
        }
    }

    pub fn update_progress(&mut self, completed: usize, downloaded_bytes: u64, speed: f64) {
        self.completed = completed;
        self.downloaded_bytes = downloaded_bytes;
        self.current_speed = speed;

        if self.completed > 0 && speed > 0.0 {
            let remaining = self.total - self.completed;
            self.eta_seconds = (remaining as f64 / speed) as u64;
        }
    }

    pub fn get_percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.completed as f32 / self.total as f32).clamp(0.0, 1.0)
        }
    }

    pub fn format_display(&self) -> String {
        let percent = self.get_percent() * 100.0;
        format!(
            "{}: {}/{} ({:.1}%) | Speed: {:.2} MB/s | ETA: {}m {}s",
            self.title,
            self.completed,
            self.total,
            percent,
            self.current_speed / (1024.0 * 1024.0),
            self.eta_seconds / 60,
            self.eta_seconds % 60
        )
    }
}

pub struct DashboardState {
    pub download_display: ProgressDisplay,
    pub upload_display: ProgressDisplay,
    pub active_peers: usize,
    pub total_peers_discovered: usize,
    pub session_start: std::time::Instant,
}

impl DashboardState {
    pub fn new() -> Self {
        Self {
            download_display: ProgressDisplay::new("Download".to_string(), 0),
            upload_display: ProgressDisplay::new("Upload".to_string(), 0),
            active_peers: 0,
            total_peers_discovered: 0,
            session_start: std::time::Instant::now(),
        }
    }

    pub fn update_download(&mut self, completed: usize, total: usize, downloaded_bytes: u64, speed: f64) {
        self.download_display.total = total;
        self.download_display.update_progress(completed, downloaded_bytes, speed);
    }

    pub fn update_upload(&mut self, completed: usize, total: usize, uploaded_bytes: u64, speed: f64) {
        self.upload_display.total = total;
        self.upload_display.update_progress(completed, uploaded_bytes, speed);
    }

    pub fn set_peer_info(&mut self, active: usize, discovered: usize) {
        self.active_peers = active;
        self.total_peers_discovered = discovered;
    }

    pub fn get_session_duration(&self) -> u64 {
        self.session_start.elapsed().as_secs()
    }

    pub fn format_dashboard(&self) -> String {
        format!(
            "╔═══════════════════════════════════════════════════════════╗\n\
             ║ Kabagi Transfer Dashboard                                ║\n\
             ╠═══════════════════════════════════════════════════════════╣\n\
             ║ {}║\n\
             ║ {}║\n\
             ╠═══════════════════════════════════════════════════════════╣\n\
             ║ Active Peers: {:<3} | Discovered: {:<3} | Session: {}m {}s║\n\
             ╚═══════════════════════════════════════════════════════════╝",
            format!("{:<59}", self.download_display.format_display()),
            format!("{:<59}", self.upload_display.format_display()),
            self.active_peers,
            self.total_peers_discovered,
            self.get_session_duration() / 60,
            self.get_session_duration() % 60
        )
    }
}

impl Default for DashboardState {
    fn default() -> Self {
        Self::new()
    }
}
