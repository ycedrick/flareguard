use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;
use tracing::warn;

use crate::db::Database;
use crate::scanner;

pub fn spawn_background_poller(db: Arc<Database>, app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Initial short delay so the UI can mount listeners before first background scan
        tokio::time::sleep(Duration::from_secs(3)).await;

        loop {
            let settings = db.get_settings().ok();
            let interval_mins = settings
                .as_ref()
                .map(|s| s.poll_interval_minutes.clamp(1, 1440))
                .unwrap_or(15);

            let has_tokens = db
                .list_token_profiles()
                .map(|t| !t.is_empty())
                .unwrap_or(false);
            let demo_mode = settings.as_ref().map(|s| s.demo_mode).unwrap_or(false);

            if has_tokens || demo_mode {
                if let Err(e) = scanner::run_full_scan(&db, Some(&app)).await {
                    warn!("Background scan failed: {e}");
                }
            }

            tokio::time::sleep(Duration::from_secs(interval_mins * 60)).await;
        }
    });
}
