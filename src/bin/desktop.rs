use iced::{
    executor, widget::{column, container, text, row, button}, 
    Application, Command, Element, Settings, Theme,
};

use kabagi::DiscoveryService;

fn main() -> iced::Result {
    App::run(Settings::default())
}

#[derive(Default)]
struct App {
    discovery_service: Option<DiscoveryService>,
    discovered_peers: Vec<String>,
    status: String,
}

#[derive(Debug, Clone)]
enum Message {
    StartDiscovery,
    StopDiscovery,
    PeerDiscovered(String),
    StatusUpdate(String),
}

impl Application for App {
    type Executor = executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = ();

    fn new(_flags: Self::Flags) -> (Self, Command<Self::Message>) {
        (
            App {
                discovery_service: None,
                discovered_peers: Vec::new(),
                status: "Idle".to_string(),
            },
            Command::none(),
        )
    }

    fn title(&self) -> String {
        String::from("Kabagi - LAN File Sharing")
    }

    fn update(&mut self, message: Self::Message) -> Command<Self::Message> {
        match message {
            Message::StartDiscovery => {
                self.status = "Starting discovery...".to_string();
                Command::none()
            }
            Message::StopDiscovery => {
                self.discovery_service = None;
                self.status = "Discovery stopped".to_string();
                Command::none()
            }
            Message::PeerDiscovered(peer) => {
                self.discovered_peers.push(peer);
                Command::none()
            }
            Message::StatusUpdate(status) => {
                self.status = status;
                Command::none()
            }
        }
    }

    fn view(&self) -> Element<Self::Message> {
        let controls = row![
            button("Start Discovery").on_press(Message::StartDiscovery),
            button("Stop Discovery").on_press(Message::StopDiscovery),
        ]
        .spacing(10);

        let peers_list = if self.discovered_peers.is_empty() {
            text("No peers discovered yet")
        } else {
            text(format!("Discovered {} peers", self.discovered_peers.len()))
        };

        let content = column![
            text("Kabagi - LAN File Sharing via Torrent").size(32),
            text(&self.status).size(14),
            controls,
            peers_list,
        ]
        .spacing(20)
        .padding(20);

        container(content)
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
            .center_x()
            .center_y()
            .into()
    }

    fn theme(&self) -> Self::Theme {
        Theme::default()
    }
}
