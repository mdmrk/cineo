use cineo_core::app::{Settings, TorrentStorage};

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct Device {
    pub free_disk_bytes: u64,
    pub memory_bytes: u64,
}

impl Device {
    pub(crate) fn buffer_bytes(self) -> u64 {
        (self.memory_bytes / 8).clamp(64 * MIB, 512 * MIB)
    }

    pub(crate) fn default_settings(self) -> Settings {
        Settings {
            torrent_storage: self.torrent_storage(),
            ..Settings::default()
        }
    }

    fn torrent_storage(self) -> TorrentStorage {
        if self.free_disk_bytes >= 8 * GIB {
            TorrentStorage::Disk4096
        } else if self.free_disk_bytes >= 4 * GIB {
            TorrentStorage::Disk2048
        } else {
            TorrentStorage::Disk1024
        }
    }
}

pub(crate) fn assume_hidden(saved: Settings, defaults: Settings) -> Settings {
    Settings {
        torrent_storage: defaults.torrent_storage,
        download_limit: defaults.download_limit,
        upload_limit: defaults.upload_limit,
        peer_limit: defaults.peer_limit,
        torrent_dht: defaults.torrent_dht,
        torrent_port: defaults.torrent_port,
        subtitle_position: defaults.subtitle_position,
        ..saved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn torrent_data_takes_at_most_half_of_the_free_disk_down_to_1_gb() {
        let storage = |free_disk_bytes| {
            let device = Device {
                free_disk_bytes,
                memory_bytes: 0,
            };
            device.default_settings().torrent_storage
        };
        assert_eq!(storage(40 * GIB), TorrentStorage::Disk4096);
        assert_eq!(storage(8 * GIB), TorrentStorage::Disk4096);
        assert_eq!(storage(8 * GIB - 1), TorrentStorage::Disk2048);
        assert_eq!(storage(4 * GIB), TorrentStorage::Disk2048);
        assert_eq!(storage(4 * GIB - 1), TorrentStorage::Disk1024);
        assert_eq!(storage(0), TorrentStorage::Disk1024);
    }

    #[test]
    fn the_player_buffer_is_an_eighth_of_the_memory_within_bounds() {
        let buffer = |memory_bytes| {
            let device = Device {
                free_disk_bytes: 0,
                memory_bytes,
            };
            device.buffer_bytes()
        };
        assert_eq!(buffer(0), 64 * MIB);
        assert_eq!(buffer(GIB), 128 * MIB);
        assert_eq!(buffer(2 * GIB), 256 * MIB);
        assert_eq!(buffer(12 * GIB), 512 * MIB);
    }
}
