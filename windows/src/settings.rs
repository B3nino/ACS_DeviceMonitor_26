//! Persistent GUI settings for ACS (Auto Connect Screen).
//!
//! Location: `ACS_SETTINGS` if set, else `%APPDATA%\AutoConnectScreen\settings.json` on Windows
//! and `~/.config/autoconnectscreen/settings.json` elsewhere.

use crate::proto::messages::Codec;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ExtendPosition {
    Left,
    #[default]
    Right,
    Top,
    Bottom,
}

impl ExtendPosition {
    pub fn from_stream_flags(flags: u8) -> Option<Self> {
        match (flags >> 4) & 0x7 {
            1 => Some(Self::Left),
            2 => Some(Self::Right),
            3 => Some(Self::Top),
            4 => Some(Self::Bottom),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSettings {
    #[serde(default = "default_true")]
    pub auto_connect_usb: bool,
    #[serde(default = "default_true")]
    pub auto_connect_wifi: bool,
    #[serde(default = "default_true")]
    pub allow_incoming_android: bool,
    #[serde(default)]
    pub force_mirror_primary: bool,
    #[serde(default = "default_true")]
    pub auto_collapse_vdd_on_idle: bool,
    #[serde(default)]
    pub extend_position: ExtendPosition,
    #[serde(default = "default_true")]
    pub startup_chime: bool,
    #[serde(default)]
    pub stream_audio: bool,
    #[serde(default = "default_true")]
    pub sync_clipboard: bool,
    #[serde(default)]
    pub selected_monitor: Option<usize>,
    #[serde(default)]
    pub preferred_codec: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_connect_usb: true,
            auto_connect_wifi: true,
            allow_incoming_android: true,
            force_mirror_primary: false,
            auto_collapse_vdd_on_idle: true,
            extend_position: ExtendPosition::Right,
            startup_chime: true,
            stream_audio: false,
            sync_clipboard: true,
            selected_monitor: None,
            preferred_codec: None,
        }
    }
}

impl AppSettings {
    pub fn default_path() -> PathBuf {
        if let Some(p) = std::env::var_os("ACS_SETTINGS") {
            return PathBuf::from(p);
        }
        let base = if cfg!(windows) {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
        } else {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".config"))
                .unwrap_or_else(|| PathBuf::from("."))
        };
        base.join(if cfg!(windows) {
            "AutoConnectScreen"
        } else {
            "autoconnectscreen"
        })
        .join("settings.json")
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn load() -> Self {
        Self::load_from(&Self::default_path())
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let mut tmp = path.as_os_str().to_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path)
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&Self::default_path())
    }

    pub fn codec(&self) -> Option<Codec> {
        match self
            .preferred_codec
            .as_deref()
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("h264" | "h.264" | "avc") => Some(Codec::H264),
            Some("hevc" | "h265" | "h.265") => Some(Codec::Hevc),
            Some("av1") => Some(Codec::Av1),
            _ => None,
        }
    }

    pub fn set_codec(&mut self, codec: Option<Codec>) {
        self.preferred_codec = codec.map(|c| c.name().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::crypto;
    use crate::util::to_hex;

    #[test]
    fn settings_defaults_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "acs-settings-{}",
            to_hex(&crypto::random_bytes::<8>())
        ));
        let path = dir.join("settings.json");

        let mut s = AppSettings::load_from(&path);
        assert!(s.auto_connect_usb);
        assert!(s.auto_connect_wifi);
        assert!(s.allow_incoming_android);
        assert!(!s.force_mirror_primary);
        assert!(s.auto_collapse_vdd_on_idle);
        assert!(s.startup_chime);
        assert!(!s.stream_audio);

        s.auto_connect_wifi = false;
        s.auto_collapse_vdd_on_idle = false;
        s.set_codec(Some(Codec::H264));
        s.save_to(&path).unwrap();

        let reloaded = AppSettings::load_from(&path);
        assert_eq!(reloaded, s);
        assert_eq!(reloaded.codec(), Some(Codec::H264));
        let _ = fs::remove_dir_all(dir);
    }
}
