use crate::manifest::{AppEntry, apps_dir};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use tokio::io::AsyncWriteExt;

pub enum InstallEvent {
    Progress {
        app_id: String,
        ratio: f32,
    },
    Finished {
        app_id: String,
        version: String,
        path: PathBuf,
    },
    Error {
        app_id: String,
        message: String,
    },
}

pub async fn download_and_verify(entry: AppEntry, tx: Sender<InstallEvent>) {
    let result = inner_download(&entry, &tx).await;
    match result {
        Ok(path) => {
            let _ = tx.send(InstallEvent::Finished {
                app_id: entry.id,
                version: entry.version,
                path,
            });
        }
        Err(message) => {
            let _ = tx.send(InstallEvent::Error {
                app_id: entry.id,
                message,
            });
        }
    }
}

async fn inner_download(entry: &AppEntry, tx: &Sender<InstallEvent>) -> Result<PathBuf, String> {
    let target_dir = apps_dir().join(&entry.id);
    tokio::fs::create_dir_all(&target_dir)
        .await
        .map_err(|e| e.to_string())?;

    let tmp_path = target_dir.join(format!("{}.tmp", entry.executable));
    let final_path = target_dir.join(&entry.executable);
    let old_path = target_dir.join(format!("{}.old", entry.executable));

    let response = reqwest::get(&entry.url)
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    let total = response.content_length().unwrap_or(0);
    let mut downloaded: u64 = 0;
    let mut stream = response.bytes_stream();
    let mut file = tokio::fs::File::create(&tmp_path)
        .await
        .map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| e.to_string())?;
        hasher.update(&bytes);
        file.write_all(&bytes).await.map_err(|e| e.to_string())?;
        downloaded += bytes.len() as u64;
        if total > 0 {
            let _ = tx.send(InstallEvent::Progress {
                app_id: entry.id.clone(),
                ratio: (downloaded as f32 / total as f32).clamp(0.0, 1.0),
            });
        }
    }

    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    if !entry.sha256.is_empty() {
        let digest = hex::encode(hasher.finalize());
        if digest.to_lowercase() != entry.sha256.to_lowercase() {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err("SHA-256 mismatch".to_string());
        }
    }

    if final_path.exists() {
        let _ = tokio::fs::remove_file(&old_path).await;
        let _ = tokio::fs::rename(&final_path, &old_path).await;
    }

    tokio::fs::rename(&tmp_path, &final_path)
        .await
        .map_err(|e| e.to_string())?;

    Ok(final_path)
}
