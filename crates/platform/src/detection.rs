use crate::Snapshot;
use std::time::{Duration, Instant};

// Exact executable basenames only. Avoid generic launchers, Java and shared runtimes.
const GAMES: &[(&str, &str)] = &[
    ("Apex Legends", "r5apex.exe"),
    ("Baldur's Gate 3", "bg3.exe"),
    ("Baldur's Gate 3", "bg3_dx11.exe"),
    ("Baldur's Gate 3", "Baldur's Gate 3"),
    ("Call of Duty", "cod.exe"),
    ("Counter-Strike 2", "cs2.exe"),
    ("Counter-Strike 2", "cs2"),
    ("Cyberpunk 2077", "Cyberpunk2077.exe"),
    ("Cyberpunk 2077", "Cyberpunk2077"),
    ("Dota 2", "dota2.exe"),
    ("Dota 2", "dota2"),
    ("Elden Ring", "eldenring.exe"),
    ("Fortnite", "FortniteClient-Win64-Shipping.exe"),
    ("Forza Horizon 5", "ForzaHorizon5.exe"),
    ("Genshin Impact", "GenshinImpact.exe"),
    ("Grand Theft Auto V", "GTA5.exe"),
    ("Grand Theft Auto V", "GTA5_Enhanced.exe"),
    ("Hades", "Hades.exe"),
    ("Hades", "Hades"),
    ("Hollow Knight", "hollow_knight.exe"),
    ("League of Legends", "League of Legends.exe"),
    ("League of Legends", "LeagueofLegends"),
    ("Marvel Rivals", "Marvel-Win64-Shipping.exe"),
    ("Minecraft Bedrock", "Minecraft.Windows.exe"),
    ("Overwatch 2", "Overwatch.exe"),
    ("PUBG", "TslGame.exe"),
    ("Red Dead Redemption 2", "RDR2.exe"),
    ("Roblox", "RobloxPlayerBeta.exe"),
    ("Roblox", "RobloxPlayer"),
    ("Rocket League", "RocketLeague.exe"),
    ("Stardew Valley", "Stardew Valley.exe"),
    ("Stardew Valley", "Stardew Valley"),
    ("Terraria", "Terraria.exe"),
    ("Terraria", "Terraria"),
    ("The Witcher 3", "witcher3.exe"),
    ("VALORANT", "VALORANT-Win64-Shipping.exe"),
];

/// Pairs of (game label, process basename). A title can have multiple executables.
pub fn catalog() -> Vec<(String, String)> {
    GAMES
        .iter()
        .map(|&(game, exe)| (game.into(), exe.into()))
        .collect()
}

/// Only expose basenames and foreground status. No command lines or window titles.
pub(crate) trait GameSource {
    fn visit(&mut self, visitor: impl FnMut(&str, Option<bool>)) -> Result<(), String>;
}

#[derive(Default)]
pub(crate) struct Detector {
    scanned: Option<Instant>,
    games: Vec<(String, String)>,
    label: Option<String>,
    foreground: Option<bool>,
    error: Option<String>,
}

impl Detector {
    pub fn update(
        &mut self,
        now: Instant,
        games: &[(String, String)],
        source: &mut impl GameSource,
        snapshot: &mut Snapshot,
    ) {
        // Cache only the recognized game and custom names, never the list of running applications.
        if self.games != games
            || self
                .scanned
                .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(2))
        {
            self.scanned = Some(now);
            if self.games != games {
                games.clone_into(&mut self.games);
            }
            let mut best = None;
            let result = source.visit(|exe, foreground| {
                let candidates = games
                    .iter()
                    .map(|(name, file)| (name.trim(), file.trim()))
                    .chain(GAMES.iter().copied());
                if let Some((index, (name, _))) =
                    candidates.enumerate().find(|(_, (name, file))| {
                        !name.is_empty() && !file.is_empty() && exe.eq_ignore_ascii_case(file)
                    })
                {
                    // The foreground game wins. Retain the previous game across alt-tab,
                    // then prefer configured order, independent of OS enumeration order.
                    let priority = (
                        foreground != Some(true),
                        self.label.as_deref() != Some(name),
                        index,
                    );
                    if best.is_none_or(|(old, _, _)| priority < old) {
                        best = Some((priority, name, foreground));
                    }
                }
            });
            self.error = result.err();
            if self.error.is_none() {
                self.label = best.map(|(_, name, _)| name.to_owned());
                self.foreground = best.and_then(|(_, _, foreground)| foreground);
            } else {
                // A failed scan is not evidence the user closed a game.
                self.foreground = None;
            }
        }
        snapshot.game.clone_from(&self.label);
        snapshot.foreground = self.foreground;
        snapshot.detection_error.clone_from(&self.error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Platform;

    #[derive(Default)]
    struct MockApps {
        apps: Vec<(&'static str, Option<bool>)>,
        scans: u32,
        failed: bool,
    }

    impl GameSource for MockApps {
        fn visit(&mut self, mut visitor: impl FnMut(&str, Option<bool>)) -> Result<(), String> {
            self.scans += 1;
            if self.failed {
                return Err("denied".into());
            }
            for &(name, focus) in &self.apps {
                visitor(name, focus);
            }
            Ok(())
        }
    }

    #[test]
    fn disabled_detection_never_enumerates_or_retains_games() {
        let mut platform = Platform::new();
        let mut apps = MockApps {
            apps: vec![("cs2.exe", Some(true))],
            ..MockApps::default()
        };
        let off = platform.sample(&[], false, &mut apps);
        assert_eq!(apps.scans, 0);
        assert_eq!(off.cpu, None, "no CPU estimate before a second sample");
        assert!(off.game.is_none());
        assert!(platform.sample(&[], true, &mut apps).game.is_some());
        assert!(platform.sample(&[], false, &mut apps).game.is_none());
        assert_eq!(apps.scans, 1);
        apps.apps.clear();
        assert!(platform.sample(&[], true, &mut apps).game.is_none());
        assert_eq!(apps.scans, 2);
    }

    #[test]
    fn exact_matching_only_and_custom_names_override_catalog() {
        let mut detector = Detector::default();
        let mut apps = MockApps {
            apps: vec![
                ("cs2.exe.bak", None),
                ("game-cs2.exe", None),
                ("javaw.exe", None),
            ],
            ..MockApps::default()
        };
        let mut snapshot = Snapshot::default();
        let now = Instant::now();
        detector.update(now, &[], &mut apps, &mut snapshot);
        assert!(snapshot.game.is_none());
        apps.apps.push(("CS2.EXE", None));
        detector.update(now, &[], &mut apps, &mut snapshot);
        assert_eq!(apps.scans, 1, "rate limit rapid refresh");
        let games = [("Custom".into(), "cs2.exe".into())];
        detector.update(now, &games, &mut apps, &mut snapshot);
        assert_eq!(snapshot.game.as_deref(), Some("Custom"));
        assert_eq!(snapshot.foreground, None);
        assert_eq!(apps.scans, 2, "config edits take effect immediately");
    }

    #[test]
    fn foreground_precedence_switching_alt_tab_and_scan_failure() {
        let mut detector = Detector::default();
        let mut apps = MockApps::default();
        let mut snapshot = Snapshot::default();
        let mut now = Instant::now();
        let mut step = |apps: &mut MockApps| {
            now += Duration::from_secs(2);
            detector.update(now, &[], apps, &mut snapshot);
            snapshot.clone()
        };
        apps.apps = vec![("cs2.exe", Some(false)), ("Dota2.exe", Some(true))];
        assert_eq!(step(&mut apps).game.as_deref(), Some("Dota 2"));
        apps.apps[1].1 = Some(false);
        let background = step(&mut apps);
        assert_eq!(background.game.as_deref(), Some("Dota 2"));
        assert_eq!(background.foreground, Some(false));
        apps.apps.push(("cs2.exe", Some(true)));
        assert_eq!(step(&mut apps).game.as_deref(), Some("Counter-Strike 2"));
        apps.failed = true;
        let denied = step(&mut apps);
        assert_eq!(denied.game.as_deref(), Some("Counter-Strike 2"));
        assert_eq!(denied.foreground, None);
        assert!(denied.detection_error.is_some());
        apps.failed = false;
        apps.apps.clear();
        assert_eq!(step(&mut apps).game, None);
    }
}
