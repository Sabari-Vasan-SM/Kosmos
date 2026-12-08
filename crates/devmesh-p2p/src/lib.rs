pub mod backoff;
pub mod error;
pub mod mdns;
pub mod ws_client;

pub use backoff::ExponentialBackoff;
pub use error::P2pError;
pub use mdns::{DiscoveredLanPeer, MdnsAnnouncement, MdnsDiscoveryService, MDNS_SERVICE_TYPE};
pub use ws_client::{ControlPlaneWsClient, WsClientConfig, WsConnectionEvent};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn backoff_respects_cap() {
        let backoff = ExponentialBackoff::default();
        assert_eq!(backoff.max_delay_for_attempt(0), Duration::from_millis(500));
        assert_eq!(backoff.max_delay_for_attempt(1), Duration::from_millis(1_000));
        assert_eq!(backoff.max_delay_for_attempt(10), Duration::from_millis(60_000));
        let sample = backoff.next_delay(3);
        assert!(sample <= Duration::from_millis(4_000));
    }
}
