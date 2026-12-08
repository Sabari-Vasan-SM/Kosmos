use std::collections::HashMap;
use std::net::IpAddr;

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use tokio::sync::mpsc;
use tracing::{debug, warn};
use uuid::Uuid;

use crate::error::P2pError;

/// Canonical mDNS service type for DevMesh LAN discovery.
pub const MDNS_SERVICE_TYPE: &str = "_devmesh._udp.local.";

/// Local device parameters advertised via mDNS TXT records.
#[derive(Debug, Clone)]
pub struct MdnsAnnouncement {
    pub device_id: Uuid,
    pub hostname: String,
    pub key_fingerprint_prefix: String,
    pub quic_port: u16,
    pub mesh_hash: String,
}

/// Discovered LAN peer hint (must still be verified via `peer_devices` + Ed25519 handshake).
#[derive(Debug, Clone)]
pub struct DiscoveredLanPeer {
    pub device_id: String,
    pub fullname: String,
    pub addresses: Vec<IpAddr>,
    pub quic_port: u16,
    pub key_fingerprint_prefix: String,
    pub mesh_hash: String,
}

/// Manages mDNS service advertisement and peer browsing for `_devmesh._udp.local.`.
pub struct MdnsDiscoveryService {
    daemon: ServiceDaemon,
    service_fullname: Option<String>,
}

impl MdnsDiscoveryService {
    pub fn new() -> Result<Self, P2pError> {
        let daemon = ServiceDaemon::new().map_err(|e| P2pError::Mdns(e.to_string()))?;
        Ok(Self {
            daemon,
            service_fullname: None,
        })
    }

    /// Advertise this device on the local subnet via `_devmesh._udp.local.`.
    pub fn advertise(&mut self, info: &MdnsAnnouncement) -> Result<(), P2pError> {
        let id_str = info.device_id.to_string();
        let prefix8: String = id_str.chars().take(8).collect();
        let instance_name = format!("{}-{}", info.hostname, prefix8);
        let host_fqdn = format!("{}.local.", info.hostname);

        let mut txt = HashMap::new();
        txt.insert("v".to_string(), "1".to_string());
        txt.insert("id".to_string(), id_str);
        txt.insert("fp".to_string(), info.key_fingerprint_prefix.clone());
        txt.insert("qport".to_string(), info.quic_port.to_string());
        txt.insert("mesh".to_string(), info.mesh_hash.clone());

        let svc = ServiceInfo::new(
            MDNS_SERVICE_TYPE,
            &instance_name,
            &host_fqdn,
            "",
            info.quic_port,
            Some(txt),
        )
        .map_err(|e| P2pError::Mdns(e.to_string()))?
        .enable_addr_auto();

        let fullname = svc.get_fullname().to_string();
        self.daemon
            .register(svc)
            .map_err(|e| P2pError::Mdns(e.to_string()))?;
        self.service_fullname = Some(fullname);
        Ok(())
    }

    /// Start browsing `_devmesh._udp.local.` and stream discovered peer hints on the returned channel.
    pub fn browse(&self, local_device_id: Uuid) -> Result<mpsc::Receiver<DiscoveredLanPeer>, P2pError> {
        let receiver = self
            .daemon
            .browse(MDNS_SERVICE_TYPE)
            .map_err(|e| P2pError::Mdns(e.to_string()))?;

        let (tx, rx) = mpsc::channel(64);
        let local_id_str = local_device_id.to_string();

        tokio::task::spawn_blocking(move || {
            while let Ok(event) = receiver.recv() {
                if let ServiceEvent::ServiceResolved(resolved) = event {
                    let props = resolved.get_properties();
                    let Some(peer_id) = props.get_property_val_str("id") else {
                        continue;
                    };
                    if peer_id == local_id_str {
                        continue;
                    }

                    let fp = props.get_property_val_str("fp").unwrap_or("").to_string();
                    let mesh = props.get_property_val_str("mesh").unwrap_or("").to_string();
                    let quic_port = props
                        .get_property_val_str("qport")
                        .and_then(|p| p.parse::<u16>().ok())
                        .unwrap_or(resolved.get_port());

                    let peer = DiscoveredLanPeer {
                        device_id: peer_id.to_string(),
                        fullname: resolved.get_fullname().to_string(),
                        addresses: resolved.get_addresses().iter().copied().collect(),
                        quic_port,
                        key_fingerprint_prefix: fp,
                        mesh_hash: mesh,
                    };

                    debug!(device_id = %peer.device_id, port = peer.quic_port, "discovered LAN peer via mDNS");
                    if tx.blocking_send(peer).is_err() {
                        break;
                    }
                }
            }
        });

        Ok(rx)
    }

    /// Unregister local mDNS advertisement and shut down the daemon.
    pub fn shutdown(self) {
        if let Some(fullname) = self.service_fullname {
            if let Err(err) = self.daemon.unregister(&fullname) {
                warn!("failed to unregister mDNS service {fullname}: {err}");
            }
        }
        let _ = self.daemon.shutdown();
    }
}
