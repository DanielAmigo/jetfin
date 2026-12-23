mod app;
mod catalog;
mod crash_reports;
#[cfg(debug_assertions)]
pub mod debug_log;
mod device_id;
mod input;
mod linked_handoff;
mod linked_store;
mod parental;
mod saved_profiles;
mod saved_servers;
mod service_credentials;
mod settings_state;
mod sign_in;
mod theme;
mod trickplay;
mod ui;
mod worker;

pub use app::{
    BurnInReplacementEnd, KattriApp, LocalPlayback, LocalPlaybackEnd, Page,
    PlaybackReportSubmitError, RuntimeAbout, SkipPromptAnswer, SkipPromptView,
};

pub use kattri_client_core::playback_reporting::PlaybackReportAction;
pub use theme::{Palette, active_palette};
pub use trickplay::SeekThumbnail;
pub use ui::profile_picker::RestartRequest;
pub use ui::{live_tv, music};

/// Return only the exact library whose bytes and signed manifest match this host.
pub fn verified_media_engine() -> Option<std::path::PathBuf> {
    use kattri_updater::engine::{EngineVerification, FsEngineStore};

    let keys = kattri_updater::Keyring::release().ok()?;
    if keys.is_empty() {
        return None;
    }
    let dir = kattri_platform::app_dirs::AppDirs::get()?.media_engine_dir();
    let provenance = FsEngineStore::inspect(dir).provenance(&keys);
    match provenance.verification {
        EngineVerification::Verified { .. } => provenance.library_path,
        _ => None,
    }
}
pub use worker::{DownloadedSubtitle, PreparedPlayback};

/// Label of the player's Search subtitles entry, from the UI catalog.
pub fn search_subtitles_label() -> &'static str {
    ui::ui_text(kattri_i18n::ids::ITEM_MENU_SEARCH_SUBTITLES)
}

/// Catalog text for a message id, for host-side chrome (e.g. the music transport bar).
/// Uses the same active catalog the UI renders from; falls back to en-US.
pub fn ui_text(id: &str) -> &'static str {
    ui::ui_text(id)
}
