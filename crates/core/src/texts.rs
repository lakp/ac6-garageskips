//! Names of the game's menu windows, as its data has them: two digits, an underscore, and a name.

/// Each such text in `data`, with its offset.
pub fn window_names(data: &[u8]) -> Vec<(usize, String)> {
    const SHORTEST: usize = 6;
    const LONGEST: usize = 64;
    let underscores = memchr::memmem::find_iter(data, b"_\0");
    let names = underscores.filter_map(|underscore| {
        let start = underscore.checked_sub(4)?;
        // A longer text that only contains this.
        if start >= 2 && data[start - 2].is_ascii_graphic() && data[start - 1] == 0 {
            return None;
        }
        let characters = data[start..].as_chunks::<2>().0.iter().take(LONGEST + 1);
        let name: Vec<_> = characters
            .map_while(|c| (c[1] == 0 && (c[0].is_ascii_alphanumeric() || c[0] == b'_')).then_some(c[0]))
            .collect();
        let end = start + 2 * name.len();
        let complete = data.get(end..end + 2) == Some(&[0, 0]) && (SHORTEST..=LONGEST).contains(&name.len());
        let numbered = name.iter().take(2).all(u8::is_ascii_digit);
        (complete && numbered).then(|| (start, String::from_utf8_lossy(&name).into_owned()))
    });
    names.collect()
}

/// Whether a window of this name may be one that the mod is to hide, or help to tell those apart.
pub fn is_wanted(name: &str) -> bool {
    const PARTS: [&str; 13] = [
        "reward",
        "got",
        "emblem",
        "blueprint",
        "tutorial",
        "help",
        "unlock",
        "movie",
        "cutscene",
        "brief",
        "sortie",
        "result",
        "archivedialog",
    ];
    let name = name.to_ascii_lowercase();
    PARTS.iter().any(|part| name.contains(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wants_popups_and_movies() {
        for name in [
            "02_GotReward",
            "02_Tutorial_Modal",
            "01_MovieForBriefing",
            "02_NowLoading_Sortie",
        ] {
            assert!(is_wanted(name), "{name}");
        }
        assert!(!is_wanted("02_Equip") && !is_wanted("01_GarageTopMenu"));
    }

    #[test]
    fn finds_only_whole_names() {
        let mut data = vec![7, 7];
        for text in [
            "02_GotReward",
            "menu:02_GotReward",
            "ab_Tutorial",
            "01_My Window",
            "01_010_MessageBox",
            "01_a",
        ] {
            data.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        }
        let found = window_names(&data);
        let names: Vec<_> = found.iter().map(|(_, n)| &n[..]).collect();
        assert_eq!(names, ["02_GotReward", "01_010_MessageBox"]);
        assert_eq!(found[0].0, 2);
        assert!(window_names(b"_\0").is_empty());
    }
}
