use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiscoveryService {
    pub instance_name: String,
    pub service_type: String,
    pub domain: String,
    pub listen_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredPeer {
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

impl DiscoveryService {
    pub fn new(instance_name: &str) -> Self {
        Self {
            instance_name: instance_name.to_string(),
            service_type: "_kabagi._tcp".to_string(),
            domain: "local.".to_string(),
            listen_port: 6881,
        }
    }

    pub fn with_port(mut self, port: u16) -> Self {
        self.listen_port = port;
        self
    }

    pub async fn publish_service(
        &self,
        port: u16,
        properties: HashMap<String, String>,
    ) -> Result<mdns_sd::ServiceDaemon, Box<dyn std::error::Error>> {
        tracing::info!(
            "Publishing service: {} on port {}",
            self.instance_name,
            port
        );

        // Create service properties for mDNS
        let mut props = Vec::new();
        for (key, val) in properties {
            props.push(format!("{}={}", key, val));
        }

        // Create service info
        let service_name = format!(
            "{}.{}{}",
            self.instance_name,
            self.service_type,
            if self.domain.ends_with('.') {
                self.domain.clone()
            } else {
                format!("{}.", self.domain)
            }
        );

        tracing::info!("Service name: {}", service_name);

        // For now, just log the attempt - actual mDNS would require specific API usage
        tracing::info!("Service properties: {:?}", props);

        // Create daemon (basic)
        let daemon = mdns_sd::ServiceDaemon::new()?;

        Ok(daemon)
    }

    pub async fn discover_peers(
        &self,
        timeout_secs: u64,
    ) -> Result<Vec<DiscoveredPeer>, Box<dyn std::error::Error>> {
        tracing::info!(
            "Discovering peers for service: {} (timeout: {}s)",
            self.service_type,
            timeout_secs
        );

        // Create daemon
        let daemon = mdns_sd::ServiceDaemon::new()?;
        
        // Browse for services
        let receiver = daemon.browse(&self.service_type)?;

        let mut peers = Vec::new();

        // Listen for services with timeout
        let timeout = std::time::Duration::from_secs(timeout_secs);
        let start = std::time::Instant::now();

        while start.elapsed() < timeout {
            match receiver.try_recv() {
                Ok(event) => {
                    match event {
                        mdns_sd::ServiceEvent::ServiceFound(name, _) => {
                            tracing::debug!("Service found: {}", name);
                        }
                        mdns_sd::ServiceEvent::ServiceResolved(info) => {
                            if let Some(addr) = info.get_addresses().iter().next() {
                                let peer = DiscoveredPeer {
                                    name: format!("{}._{}local",
                                        info.get_fullname()
                                            .split('.')
                                            .next()
                                            .unwrap_or("unknown"),
                                        ""
                                    ),
                                    address: IpAddr::V4(*addr),
                                    port: info.get_port(),
                                    properties: HashMap::new(),
                                };

                                if !peers.iter().any(|p: &DiscoveredPeer| p.name == peer.name) {
                                    tracing::info!(
                                        "Discovered peer: {} at {}:{}",
                                        peer.name,
                                        peer.address,
                                        peer.port
                                    );
                                    peers.push(peer);
                                }
                            }
                        }
                        mdns_sd::ServiceEvent::ServiceRemoved(_, name) => {
                            peers.retain(|p| p.name != name);
                            tracing::info!("Peer removed: {}", name);
                        }
                        _ => {}
                    }
                }
                Err(_) => {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
            }
        }

        tracing::info!("Discovery complete: found {} peers", peers.len());
        Ok(peers)
    }

    async fn get_local_ip(&self) -> Result<IpAddr, Box<dyn std::error::Error>> {
        // Try to find a non-localhost IP
        for iface in pnet::datalink::interfaces() {
            for ip in iface.ips {
                match ip.ip() {
                    IpAddr::V4(addr) if !addr.is_loopback() && !addr.is_link_local() => {
                        return Ok(IpAddr::V4(addr));
                    }
                    _ => {}
                }
            }
        }

        // Fallback to localhost
        Ok("127.0.0.1".parse()?)
    }
}

impl DiscoveredPeer {
    pub fn get_property(&self, key: &str) -> Option<String> {
        self.properties.get(key).cloned()
    }

    pub fn is_online(&self) -> bool {
        // Check if peer has recent activity
        if let Some(timestamp) = self.get_property("last_seen") {
            if let Ok(last_seen) = timestamp.parse::<u64>() {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                return now - last_seen < 300; // 5 minutes
            }
        }
        true
    }
}
