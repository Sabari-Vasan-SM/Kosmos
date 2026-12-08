use rand::RngCore;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tracing::{info, warn};

/// Default localhost port for the DevMesh local integration API.
pub const LOCAL_API_ADDR: &str = "127.0.0.1:47200";

/// Generate an ephemeral 256-bit bearer token for authenticating localhost CLI requests.
pub fn generate_ephemeral_token() -> String {
    let mut buf = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

/// Start a minimal localhost-only HTTP health/status endpoint bound to `127.0.0.1:47200`.
pub async fn spawn_local_api(device_id: String, key_fingerprint: String) {
    let token = generate_ephemeral_token();
    let listener = match TcpListener::bind(LOCAL_API_ADDR).await {
        Ok(l) => l,
        Err(e) => {
            warn!("Local API failed to bind {LOCAL_API_ADDR}: {e}");
            return;
        }
    };

    info!("Local API listening on http://{LOCAL_API_ADDR}");

    loop {
        let Ok((mut socket, _)) = listener.accept().await else {
            continue;
        };
        let dev_id = device_id.clone();
        let fp = key_fingerprint.clone();
        let expected_auth = format!("Authorization: Bearer {token}");

        tokio::spawn(async move {
            let mut buf = [0u8; 2048];
            let Ok(n) = socket.read(&mut buf).await else {
                return;
            };
            let req = String::from_utf8_lossy(&buf[..n]);

            let (status, body) = if req.starts_with("GET /health ") {
                ("200 OK", r#"{"status":"ok"}"#.to_string())
            } else if req.starts_with("GET /api/v1/status ") {
                if !req.lines().any(|l| l.trim().eq_ignore_ascii_case(&expected_auth)) {
                    ("401 Unauthorized", r#"{"error":"unauthorized"}"#.to_string())
                } else {
                    (
                        "200 OK",
                        serde_json::json!({
                            "device_id": dev_id,
                            "key_fingerprint": fp,
                            "status": "online"
                        })
                        .to_string(),
                    )
                }
            } else {
                ("404 Not Found", r#"{"error":"not_found"}"#.to_string())
            };

            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        });
    }
}
