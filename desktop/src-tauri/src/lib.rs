mod ipc;
mod local_api;

use std::path::PathBuf;
use std::sync::Arc;

use devmesh_crypto::{DeviceIdentity, HybridKeyStore, KeyStore};
use devmesh_storage::{LocalIdentityRecord, LocalIdentityRepo, StoragePool};
use sha2::{Digest, Sha256};
use sysinfo::System;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

use crate::ipc::devices::{
    claim_pairing, get_local_device_status, initiate_pairing, list_paired_devices, revoke_device,
    DesktopState,
};

fn derive_fallback_secret(device_name: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"devmesh-desktop-keystore-v1:");
    hasher.update(device_name.as_bytes());
    hasher.finalize().into()
}

async fn init_desktop_state() -> Result<DesktopState, Box<dyn std::error::Error>> {
    let data_dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("devmesh");
    std::fs::create_dir_all(&data_dir)?;

    let storage = StoragePool::open(data_dir.join("devmesh.db")).await?;
    let device_name = System::host_name().unwrap_or_else(|| "devmesh-desktop".to_string());
    let keystore = HybridKeyStore::new(data_dir.join("keystore"), &derive_fallback_secret(&device_name));

    let identity = match keystore.load_identity("default") {
        Ok(id) => id,
        Err(_) => {
            let fresh = DeviceIdentity::generate();
            keystore.save_identity("default", &fresh)?;
            fresh
        }
    };

    let repo = LocalIdentityRepo::new(storage.inner());
    let profile = match repo.get().await? {
        Some(existing) => existing,
        None => {
            let rec = LocalIdentityRecord {
                device_id: Uuid::now_v7().to_string(),
                user_id: None,
                device_name,
                ed25519_public_key: identity.ed25519_pubkey_b64(),
                x25519_public_key: identity.x25519_pubkey_b64(),
                key_fingerprint: identity.key_fingerprint(),
                control_plane_url: std::env::var("DEVMESH_CONTROL_PLANE_URL")
                    .unwrap_or_else(|_| "http://127.0.0.1:8000".to_string()),
                paired_at: None,
            };
            repo.upsert(&rec).await?;
            rec
        }
    };

    Ok(DesktopState {
        identity: Arc::new(identity),
        profile,
        storage,
        http_client: reqwest::Client::new(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse().unwrap()))
        .try_init();

    let state = tauri::async_runtime::block_on(init_desktop_state())
        .expect("failed to initialize DevMesh desktop state");

    let dev_id = state.profile.device_id.clone();
    let fp = state.profile.key_fingerprint.clone();

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            // Spawn localhost-only integration API.
            tauri::async_runtime::spawn(local_api::spawn_local_api(dev_id.clone(), fp.clone()));

            // Configure minimal system tray menu.
            let show_item = MenuItem::with_id(app, "show", "Open DevMesh", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit DevMesh", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_local_device_status,
            list_paired_devices,
            initiate_pairing,
            claim_pairing,
            revoke_device,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DevMesh desktop application");
}
