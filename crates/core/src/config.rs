//! The settings in `ac6-garageskips.ini`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub disable_garage_dialogue: bool,
    /// Before the messages and the menu.
    pub disable_garage_delays: bool,
    pub disable_unlock_messages: bool,
    pub disable_tutorials: bool,
    /// Only those that start by themselves.
    pub disable_mission_briefings: bool,
    /// In real time, like the next two.
    pub disable_launch_scenes: bool,
    /// The AC starts up at the beginning of a sortie.
    pub disable_startup_scenes: bool,
    /// Those of the story, with the endings.
    pub disable_mission_scenes: bool,
    /// With the endings and the credits.
    pub disable_story_movies: bool,
    pub disable_emblem_notifications: bool,
    pub disable_blueprint_notifications: bool,
    pub disable_part_notifications: bool,
    pub disable_ost_notifications: bool,
    pub disable_loghunt_notifications: bool,
    pub disable_data_log_notifications: bool,
    /// Write a log next to the DLL. To become false by default with the first public release.
    pub write_log: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            disable_garage_dialogue: true,
            disable_garage_delays: true,
            disable_unlock_messages: true,
            disable_tutorials: true,
            disable_mission_briefings: true,
            disable_launch_scenes: true,
            disable_startup_scenes: true,
            disable_mission_scenes: true,
            disable_story_movies: true,
            disable_emblem_notifications: true,
            disable_blueprint_notifications: true,
            disable_part_notifications: false,
            disable_ost_notifications: true,
            disable_loghunt_notifications: true,
            disable_data_log_notifications: true,
            write_log: true,
        }
    }
}

impl Config {
    /// Whether any scene in real time is to be skipped.
    pub fn skips_scenes(&self) -> bool {
        self.disable_launch_scenes || self.disable_startup_scenes || self.disable_mission_scenes
    }

    /// Has all scenes play, for when they cannot be skipped.
    pub fn keep_scenes(&mut self) {
        self.disable_launch_scenes = false;
        self.disable_startup_scenes = false;
        self.disable_mission_scenes = false;
    }

    /// Whether any movie is to be skipped.
    pub fn skips_movies(&self) -> bool {
        self.disable_mission_briefings || self.disable_story_movies
    }

    /// Has all movies play, for when they cannot be stopped.
    pub fn keep_movies(&mut self) {
        self.disable_mission_briefings = false;
        self.disable_story_movies = false;
    }

    /// Parses INI text. Bad lines keep the default and are returned as warnings.
    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let mut config = Self::default();
        let mut warnings = Vec::new();
        let mut section = String::new();
        for (i, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = raw.split([';', '#']).next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.trim().to_ascii_lowercase();
                continue;
            }
            let result = match line.split_once('=') {
                Some((key, value)) => config.set(&section, &key.trim().to_ascii_lowercase(), value.trim()),
                None => Err("expected setting = value".to_owned()),
            };
            if let Err(e) = result {
                warnings.push(format!("ini line {}: {e}", i + 1));
            }
        }
        (config, warnings)
    }

    fn set(&mut self, section: &str, key: &str, value: &str) -> Result<(), String> {
        match (section, key) {
            ("garage", "disable_garage_dialogue") => self.disable_garage_dialogue = boolean(value)?,
            ("garage", "disable_garage_delays") => self.disable_garage_delays = boolean(value)?,
            ("garage", "disable_unlock_messages") => self.disable_unlock_messages = boolean(value)?,
            ("garage", "disable_tutorials") => self.disable_tutorials = boolean(value)?,
            ("garage", "disable_mission_briefings") => self.disable_mission_briefings = boolean(value)?,
            ("garage", "disable_launch_scenes") => self.disable_launch_scenes = boolean(value)?,
            ("garage", "disable_startup_scenes") => self.disable_startup_scenes = boolean(value)?,
            ("garage", "disable_mission_scenes") => self.disable_mission_scenes = boolean(value)?,
            ("garage", "disable_story_movies") => self.disable_story_movies = boolean(value)?,
            ("rewards", "disable_emblem_notifications") => self.disable_emblem_notifications = boolean(value)?,
            ("rewards", "disable_blueprint_notifications") => self.disable_blueprint_notifications = boolean(value)?,
            ("rewards", "disable_part_notifications") => self.disable_part_notifications = boolean(value)?,
            ("rewards", "disable_ost_notifications") => self.disable_ost_notifications = boolean(value)?,
            ("rewards", "disable_loghunt_notifications") => self.disable_loghunt_notifications = boolean(value)?,
            ("rewards", "disable_data_log_notifications") => self.disable_data_log_notifications = boolean(value)?,
            ("log", "write_log") => self.write_log = boolean(value)?,
            _ => return Err(format!("unknown setting [{section}] {key}")),
        }
        Ok(())
    }
}

fn boolean(value: &str) -> Result<bool, String> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Ok(true),
        "false" | "no" | "off" | "0" => Ok(false),
        _ => Err(format!("\"{value}\" is not true or false")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_ini_is_the_defaults() {
        let (config, warnings) = Config::parse(include_str!("../../../dist/ac6-garageskips.ini"));
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(config, Config::default());
    }

    #[test]
    fn keeps_what_cannot_be_skipped() {
        let mut config = Config::default();
        assert!(config.skips_scenes() && config.skips_movies());
        config.keep_scenes();
        assert!(!config.skips_scenes() && config.skips_movies());
        config.keep_movies();
        assert!(!config.skips_movies() && config.disable_garage_dialogue);
    }

    #[test]
    fn reads_values_and_reports_bad_lines() {
        let (config, warnings) = Config::parse("\u{feff}[Log]\r\nWrite_Log = off ; comment\r\nnope\n[other]\na=1");
        assert!(!config.write_log);
        assert_eq!(warnings.len(), 2);
        let (config, warnings) = Config::parse("[garage]\ndisable_tutorials = false\n[log]\ndisable_tutorials = true");
        assert!(!config.disable_tutorials && config.disable_unlock_messages);
        assert_eq!(warnings.len(), 1, "a setting in the wrong section");
        let (config, warnings) = Config::parse("[log]\nwrite_log = maybe");
        assert_eq!((config, warnings.len()), (Config::default(), 1));
    }
}
