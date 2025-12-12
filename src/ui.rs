use iced::widget::{column, row, text};

pub fn header_text() -> String {
    "Kabagi - LAN File Sharing".to_string()
}

pub fn format_status(status: &str) -> String {
    format!("Status: {}", status)
}
