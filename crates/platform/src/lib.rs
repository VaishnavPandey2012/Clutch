//! Read-only game detection and system metrics, plus explicit media and shortcut actions.
//! Construct [Hotkeys] on the GUI thread. Use [Platform] and [media] on a worker thread.

mod detection;
mod shortcuts;

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(any(windows, target_os = "macos")), path = "unix.rs")]
mod native;

pub use detection::catalog;
use detection::{Detector, GameSource};
pub use native::media;
pub use shortcuts::Hotkeys;
use std::time::Instant;
use sysinfo::{MINIMUM_CPU_UPDATE_INTERVAL, MemoryRefreshKind, System};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Media {
    Previous,
    PlayPause,
    Next,
}

/// Compiled integrations. Player availability, permission and registration are still checked at use.
pub struct Capabilities {
    pub foreground: bool,
    pub media: &'static str,
    pub shortcuts: &'static str,
}

pub const fn capabilities() -> Capabilities {
    native::CAPABILITIES
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub game: Option<String>,
    /// None if no game is detected or the platform cannot resolve focus.
    pub foreground: Option<bool>,
    pub detection_error: Option<String>,
    /// Percentage of total CPU capacity across all cores.
    pub cpu: Option<f32>,
    /// Mean OS-reported frequency across logical CPUs with a nonzero reading.
    pub clock_mhz: Option<u64>,
    /// Percentage of installed physical memory in use.
    pub ram: Option<f32>,
    /// Installed physical memory in GiB.
    pub memory_gb: Option<f32>,
}

pub struct Platform {
    metrics: Option<System>,
    sampled_at: Option<Instant>,
    cpu: Option<f32>,
    clock_enabled: bool,
    detector: Detector,
}

impl Default for Platform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform {
    pub fn new() -> Self {
        Self {
            metrics: System::new().ok(),
            sampled_at: None,
            cpu: None,
            clock_enabled: false,
            detector: Detector::default(),
        }
    }

    /// Skip the extra frequency query entirely unless the clock widget is selected.
    pub fn set_clock(&mut self, enabled: bool) {
        self.clock_enabled = enabled;
    }

    /// Call about once a second. Disabling detection skips process enumeration entirely.
    pub fn poll(&mut self, games: &[(String, String)], detection: bool) -> Snapshot {
        self.sample(games, detection, &mut native::Applications)
    }

    fn sample(
        &mut self,
        games: &[(String, String)],
        detection: bool,
        source: &mut impl GameSource,
    ) -> Snapshot {
        let now = Instant::now();
        let mut snapshot = Snapshot::default();
        if detection {
            self.detector.update(now, games, source, &mut snapshot);
        } else {
            self.detector = Detector::default();
        }
        let Some(metrics) = &mut self.metrics else {
            return snapshot;
        };
        if self
            .sampled_at
            .is_none_or(|prev| now.duration_since(prev) >= MINIMUM_CPU_UPDATE_INTERVAL)
        {
            metrics.refresh_cpu_usage();
            // The first sample establishes the CPU time baseline.
            if self.sampled_at.replace(now).is_some() && !metrics.cpus().is_empty() {
                let usage = metrics.global_cpu_usage();
                self.cpu = usage.is_finite().then_some(usage.clamp(0.0, 100.0));
            }
        }
        if self.clock_enabled {
            metrics.refresh_cpu_frequency();
            snapshot.clock_mhz = mean_clock(metrics.cpus().iter().map(sysinfo::Cpu::frequency));
        }
        metrics.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let total = metrics.total_memory() as f32;
        let used = metrics.used_memory() as f32;
        snapshot.cpu = self.cpu;
        if total > 0. {
            snapshot.ram = Some((100. * used / total).clamp(0., 100.));
            snapshot.memory_gb = Some(total / 1_073_741_824.);
        }
        snapshot
    }
}

fn mean_clock(values: impl Iterator<Item = u64>) -> Option<u64> {
    let (total, count) = values
        .filter(|&value| value != 0)
        .fold((0u128, 0u128), |(sum, n), mhz| {
            (sum + u128::from(mhz), n + 1)
        });
    total.checked_div(count).map(|mhz| mhz as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequency_ignores_unavailable_cores_and_is_opt_in() {
        assert_eq!(mean_clock([0, 0].into_iter()), None);
        assert_eq!(mean_clock([2200, 0, 3200].into_iter()), Some(2700));
        let mut monitor = Platform::new();
        assert_eq!(monitor.poll(&[], false).clock_mhz, None);
        monitor.set_clock(true);
        assert!(monitor.poll(&[], false).clock_mhz.is_none_or(|v| v > 0));
        monitor.set_clock(false);
        assert_eq!(monitor.poll(&[], false).clock_mhz, None);
    }
}
