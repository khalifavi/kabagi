use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};

/// Default Kabagi service type, including the mDNS domain.
pub const SERVICE_TYPE: &str = "_kabagi._tcp.local.";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiscoveryService {
    pub instance_name: String,
    pub service_type: String,
    pub domain: String,
    pub listen_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    /// Full mDNS service name, used for removal events.
    pub fullname: String,
    pub name: String,
    pub address: IpAddr,
    pub port: u16,
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct PeerInfo {
    pub peer_id: String,
    pub address: IpAddr,
    pub port: u16,
    pub name: String,
    pub torrent_name: Option<String>,
    pub available_pieces: Option<Vec<bool>>,
}

/// A long-running browse session used by the desktop engine.
///
/// The daemon is kept alive for the lifetime of the session. `poll` blocks for
/// at most the given timeout and returns the currently known peers.
pub struct DiscoverySession {
    _daemon: ServiceDaemon,
    receiver: mdns_sd::Receiver<ServiceEvent>,
    peers: HashMap<String, DiscoveredPeer>,
    local_fullname: String,
}

impl DiscoverySession {
    /// Publish this instance and start browsing for other Kabagi peers.
    pub fn start(
        instance_name: &str,
        port: u16,
        properties: HashMap<String, String>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let daemon = ServiceDaemon::new()?;
        let host = service_host(instance_name);
        let address = local_ipv4().unwrap_or(Ipv4Addr::LOCALHOST);
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            instance_name,
            &host,
            address,
            port,
            properties,
        )?;
        let local_fullname = info.get_fullname().to_string();
        daemon.register(info)?;
        let receiver = daemon.browse(SERVICE_TYPE)?;

        Ok(Self {
            _daemon: daemon,
            receiver,
            peers: HashMap::new(),
            local_fullname,
        })
    }

    /// Drain available mDNS events for `timeout` and return the current peers.
    pub fn poll(&mut self, timeout: Duration) -> Vec<DiscoveredPeer> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            match self.receiver.recv_timeout(remaining) {
                Ok(ServiceEvent::ServiceResolved(info)) => {
                    let fullname = info.get_fullname().to_string();
                    if fullname == self.local_fullname {
                        continue;
                    }
                    if let Some(peer) = peer_from_service(&info) {
                        self.peers.insert(fullname, peer);
                    }
                }
                Ok(ServiceEvent::ServiceRemoved(_, fullname)) => {
                    self.peers.remove(&fullname);
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        sorted_peers(&self.peers)
    }

    pub fn local_fullname(&self) -> &str {
        &self.local_fullname
    }
}

impl DiscoveryService {
    pub fn new(instance_name: &str) -> Self {
        Self {
            instance_name: instance_name.to_string(),
            service_type: SERVICE_TYPE.to_string(),
            domain: "local.".to_string(),
            listen_port: 6881,
        }
    }

    pub fn with_port(mut self, port: u16) -> Self {
        self.listen_port = port;
        self
    }

    /// Publish a service on the LAN. The returned daemon must be kept alive.
    pub async fn publish_service(
        &self,
        port: u16,
        properties: HashMap<String, String>,
    ) -> Result<ServiceDaemon, Box<dyn std::error::Error>> {
        let daemon = ServiceDaemon::new()?;
        let host = service_host(&self.instance_name);
        let address = local_ipv4().unwrap_or(Ipv4Addr::LOCALHOST);
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            &self.instance_name,
            &host,
            address,
            port,
            properties,
        )?;

        tracing::info!("Publishing {} on {}:{}", info.get_fullname(), address, port);
        daemon.register(info)?;
        Ok(daemon)
    }

    /// One-shot discovery used by the CLI.
    pub async fn discover_peers(
        &self,
        timeout_secs: u64,
    ) -> Result<Vec<DiscoveredPeer>, Box<dyn std::error::Error>> {
        let service_type = normalize_service_type(&self.service_type);
        let daemon = ServiceDaemon::new()?;
        let receiver = daemon.browse(&service_type)?;
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        let mut peers: HashMap<String, DiscoveredPeer> = HashMap::new();

        while Instant::now() < deadline {
            match receiver.try_recv() {
                Ok(ServiceEvent::ServiceResolved(info)) => {
                    if let Some(peer) = peer_from_service(&info) {
                        peers.insert(peer.fullname.clone(), peer);
                    }
                }
                Ok(ServiceEvent::ServiceRemoved(_, fullname)) => {
                    peers.remove(&fullname);
                }
                Ok(_) => {}
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }

        Ok(sorted_peers(&peers))
    }
}

pub fn normalize_service_type(service_type: &str) -> String {
    if service_type.ends_with(".local.") {
        service_type.to_string()
    } else if service_type.ends_with(".local") {
        format!("{service_type}.")
    } else {
        format!("{service_type}.local.")
    }
}

fn service_host(instance_name: &str) -> String {
    let host: String = instance_name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    let host = if host.is_empty() {
        "kabagi".to_string()
    } else {
        host
    };
    format!("{host}.local.")
}

pub fn local_ipv4() -> Option<Ipv4Addr> {
    for iface in pnet::datalink::interfaces() {
        for ip in iface.ips {
            if let IpAddr::V4(address) = ip.ip() {
                if !address.is_loopback() && !address.is_link_local() {
                    return Some(address);
                }
            }
        }
    }
    None
}

fn peer_from_service(info: &ServiceInfo) -> Option<DiscoveredPeer> {
    let address = info.get_addresses().iter().next().copied()?;
    let fullname = info.get_fullname().to_string();
    let name = fullname.split('.').next().unwrap_or("unknown").to_string();

    let mut properties = HashMap::new();
    for property in info.get_properties().iter() {
        properties.insert(property.key().to_string(), property.val_str().to_string());
    }
    properties.insert("last_seen".to_string(), unix_timestamp().to_string());

    Some(DiscoveredPeer {
        fullname,
        name,
        address: IpAddr::V4(address),
        port: info.get_port(),
        properties,
    })
}

fn sorted_peers(peers: &HashMap<String, DiscoveredPeer>) -> Vec<DiscoveredPeer> {
    let mut peers: Vec<_> = peers.values().cloned().collect();
    peers.sort_by(|left, right| left.name.cmp(&right.name));
    peers
}

fn unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

impl DiscoveredPeer {
    pub fn get_property(&self, key: &str) -> Option<String> {
        self.properties.get(key).cloned()
    }

    pub fn is_online(&self) -> bool {
        if let Some(timestamp) = self.get_property("last_seen") {
            if let Ok(last_seen) = timestamp.parse::<u64>() {
                return unix_timestamp().saturating_sub(last_seen) < 300;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_type_is_normalized() {
        assert_eq!(
            normalize_service_type("_kabagi._tcp"),
            "_kabagi._tcp.local."
        );
        assert_eq!(
            normalize_service_type("_kabagi._tcp.local"),
            "_kabagi._tcp.local."
        );
        assert_eq!(
            normalize_service_type("_kabagi._tcp.local."),
            "_kabagi._tcp.local."
        );
    }

    #[test]
    fn hosts_are_dns_safe() {
        assert_eq!(service_host("alif laptop"), "alif-laptop.local.");
        assert_eq!(service_host(""), "kabagi.local.");
        assert_eq!(service_host("kabagi_1"), "kabagi-1.local.");
    }
}
