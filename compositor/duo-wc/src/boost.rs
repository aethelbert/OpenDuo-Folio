//! The processor at full speed while an app starts.
//!
//! A start is one busy thread after another (the launcher, the linker, the toolkit, the app), each
//! on a core that was idle a moment ago, and the kernel's governor (schedutil) raises a core's
//! speed only once it has been busy for a while. Measured on the phone on 2026-12-13: the cores
//! averaged 1.1 to 1.8 GHz of 1.8 to 2.8 during a start, and the same cold starts took 0.7 s
//! instead of 1.5 s (Files), 2.5 s instead of 3.1 s (Firefox) with the cores held at their
//! maximum (docs/hardware/app-starts.md).
//!
//! So duo-wc raises the lowest speed each cluster may run at to its highest from the moment an app
//! is started until a moment after its first picture, [`LONGEST`] at most. The files are root's:
//! systemd opens them for duo-wc alone (`OpenFile=` in duo-wc.service, the names
//! [`FD_PREFIX`]N), and only duo-wc's own starts and the shell's hint begin it (crate::ipc), so no
//! app can hold the phone at full speed this way. Without the files (the simulator, another
//! phone) nothing happens.

use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt as _;
use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use tracing::{debug, info, warn};

use crate::state::DuoWc;

/// What the unit names the descriptors: this and the cpufreq policy's number.
pub const FD_PREFIX: &str = "cpu-min-freq-";

/// The boost ends this long after the start whatever happened: an app that never shows a window,
/// or one that waits for all of Android.
pub const LONGEST: Duration = Duration::from_secs(5);

/// And this long after the app's first picture, which it is still filling.
pub const AFTER_PICTURE: Duration = Duration::from_millis(500);

/// One cluster's `scaling_min_freq`.
#[derive(Debug)]
struct Cluster {
    file: File,
    /// What it may go down to when nothing starts (kHz, the hardware's own lowest).
    low: u32,
    /// Its highest speed (kHz).
    high: u32,
}

/// The clusters and until when they are held.
#[derive(Debug, Default)]
pub struct Boost {
    clusters: Vec<Cluster>,
    until: Option<Instant>,
}

impl Cluster {
    /// The cluster of cpufreq policy `n`, its file already open; None when it cannot be read.
    fn new(n: u32, file: File) -> Option<Self> {
        let read = |what: &str| -> Option<u32> {
            let path = format!("/sys/devices/system/cpu/cpufreq/policy{n}/{what}");
            std::fs::read_to_string(path).ok()?.trim().parse().ok()
        };
        Some(Self { file, low: read("cpuinfo_min_freq")?, high: read("cpuinfo_max_freq")? })
    }

    fn write(&self, khz: u32) {
        if let Err(e) = self.file.write_all_at(format!("{khz}\n").as_bytes(), 0) {
            warn!(khz, "cannot set the processor's lowest speed: {e}");
        }
    }
}

impl Boost {
    fn new(clusters: Vec<Cluster>) -> Self {
        // A duo-wc that died while it held them left them high.
        clusters.iter().for_each(|c| c.write(c.low));
        Self { clusters, until: None }
    }

    /// From what systemd handed over (the descriptors' names, [`FD_PREFIX`]).
    pub fn from_fds(fds: Vec<(String, OwnedFd)>) -> Self {
        let clusters: Vec<_> = fds
            .into_iter()
            .filter_map(|(name, fd)| Cluster::new(policy_of(&name)?, File::from(fd)))
            .collect();
        info!(clusters = clusters.len(), "full speed while an app starts");
        Self::new(clusters)
    }

    /// An app starts at `now`. Whether there is anything to hold (then [`Self::tick`] is due).
    fn start(&mut self, now: Instant) -> bool {
        if self.clusters.is_empty() {
            return false;
        }
        if self.until.is_none() {
            self.clusters.iter().for_each(|c| c.write(c.high));
        }
        self.until = Some(now + LONGEST);
        true
    }

    /// A started app shows its first picture at `now`. Whether a tick is due earlier than before.
    fn picture(&mut self, now: Instant) -> bool {
        let end = now + AFTER_PICTURE;
        match &mut self.until {
            Some(until) if end < *until => {
                *until = end;
                true
            }
            _ => false,
        }
    }

    /// How long still at `now`; None when it is over (and then the clusters are let go).
    fn tick(&mut self, now: Instant) -> Option<Duration> {
        let left = self.until?.saturating_duration_since(now);
        if left.is_zero() {
            self.until = None;
            self.clusters.iter().for_each(|c| c.write(c.low));
            debug!("full speed over");
            return None;
        }
        Some(left)
    }
}

/// The cpufreq policy a descriptor's name is for.
pub fn policy_of(name: &str) -> Option<u32> {
    name.strip_prefix(FD_PREFIX)?.parse().ok()
}

impl DuoWc {
    /// An app is being started: full speed until it shows itself.
    pub fn boost_start(&mut self) {
        if self.boost.start(Instant::now()) {
            self.boost_tick_in(LONGEST);
        }
    }

    /// A started app drew its first picture.
    pub fn boost_picture(&mut self) {
        if self.boost.picture(Instant::now()) {
            self.boost_tick_in(AFTER_PICTURE);
        }
    }

    fn boost_tick_in(&mut self, after: Duration) {
        let timer = Timer::from_duration(after);
        let held = self.loop_handle.insert_source(timer, |_, _, state: &mut DuoWc| {
            match state.boost.tick(Instant::now()) {
                Some(left) => TimeoutAction::ToDuration(left),
                None => TimeoutAction::Drop,
            }
        });
        if let Err(e) = held {
            warn!("no timer for the full speed: {e}");
            self.boost.until = Some(Instant::now());
            self.boost.tick(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cluster(name: &str) -> (Cluster, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("duo-wc-boost-{}-{name}", std::process::id()));
        std::fs::write(&path, "0000000\n").unwrap();
        let file = File::options().write(true).open(&path).unwrap();
        (Cluster { file, low: 300_000, high: 1_804_800 }, path)
    }

    fn value(path: &std::path::Path) -> String {
        std::fs::read_to_string(path).unwrap().lines().next().unwrap_or_default().to_owned()
    }

    #[test]
    fn held_from_the_start_until_a_moment_after_the_picture() {
        let (c, path) = cluster("picture");
        let mut b = Boost::new(vec![c]);
        assert_eq!(value(&path), "300000", "a duo-wc that died while holding left it high");
        let t = Instant::now();
        b.start(t);
        assert_eq!(value(&path), "1804800");
        b.picture(t + Duration::from_millis(900));
        assert!(b.tick(t + Duration::from_millis(1000)).is_some());
        assert_eq!(value(&path), "1804800");
        assert_eq!(b.tick(t + Duration::from_millis(1400)), None);
        assert_eq!(value(&path), "300000");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn never_longer_than_the_longest() {
        let (c, path) = cluster("longest");
        let mut b = Boost::new(vec![c]);
        let t = Instant::now();
        b.start(t);
        assert_eq!(b.tick(t), Some(LONGEST));
        assert_eq!(b.tick(t + LONGEST), None);
        assert_eq!(value(&path), "300000");
        // a picture that comes after that starts nothing
        b.picture(t + LONGEST * 2);
        assert_eq!(b.tick(t + LONGEST * 2), None);
        assert_eq!(value(&path), "300000");
        // nor does one late in the hold make it longer
        b.start(t);
        b.picture(t + LONGEST - Duration::from_millis(100));
        assert_eq!(b.tick(t + LONGEST), None);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn another_start_holds_on() {
        let (c, path) = cluster("another");
        let mut b = Boost::new(vec![c]);
        let t = Instant::now();
        b.start(t);
        b.picture(t + Duration::from_secs(1));
        b.start(t + Duration::from_millis(1200));
        assert!(b.tick(t + Duration::from_secs(2)).is_some(), "the second app is still starting");
        assert_eq!(value(&path), "1804800");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn nothing_to_hold_is_nothing_to_do() {
        let mut b = Boost::default();
        let t = Instant::now();
        assert!(!b.start(t));
        assert_eq!(b.tick(t), None);
    }

    #[test]
    fn the_units_names() {
        assert_eq!(policy_of("cpu-min-freq-4"), Some(4));
        for other in ["duo-wc-locked", "cpu-min-freq-", "cpu-min-freq-x", "cpu-min-freq-../4", "4"] {
            assert_eq!(policy_of(other), None, "{other}");
        }
    }
}
