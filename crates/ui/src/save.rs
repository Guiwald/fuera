//! Saved progress and settings: a plain `key=value` text, written by the host where it can (file, browser storage).

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Save {
    map: BTreeMap<String, String>,
    pub dirty: bool,
}

impl Save {
    pub fn parse(text: &str) -> Save {
        let mut map = BTreeMap::new();
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        Save { map, dirty: false }
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        for (k, v) in &self.map {
            s.push_str(k);
            s.push('=');
            s.push_str(v);
            s.push('\n');
        }
        s
    }

    pub fn get(&self, k: &str) -> Option<&str> {
        self.map.get(k).map(|s| s.as_str())
    }

    pub fn get_u32(&self, k: &str) -> u32 {
        self.get(k).and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    pub fn get_bool(&self, k: &str, default: bool) -> bool {
        self.get(k).map(|v| v == "1").unwrap_or(default)
    }

    pub fn set(&mut self, k: &str, v: impl ToString) {
        let v = v.to_string();
        if self.map.get(k) != Some(&v) {
            self.map.insert(k.to_string(), v);
            self.dirty = true;
        }
    }

    pub fn keys_with_prefix<'a>(&'a self, p: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.map.range(p.to_string()..).take_while(move |(k, _)| k.starts_with(p)).map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// Two copies of the app (two tabs) share one save: what this one changed since `base`, the last text it read or wrote,
/// put on top of what the other has written since (`theirs`). A level keeps its best result.
pub fn merge(base: &str, mine: &str, theirs: &str) -> String {
    let (base, mine, mut out) = (Save::parse(base), Save::parse(mine), Save::parse(theirs));
    for (k, v) in &mine.map {
        let level = k.strip_prefix('c').is_some_and(|n| n.parse::<u32>().is_ok());
        if base.get(k) != Some(v) && !(level && out.get_u32(k) > mine.get_u32(k)) {
            out.map.insert(k.clone(), v.clone());
        }
    }
    out.to_text()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_tabs_keep_each_other_s_progress() {
        let start = "c0=3\nlang=fr\nm.w:casa|n=1\n";
        // Tab A wins level 1; tab B, opened before, reviews a word, then changes a setting.
        let a = "c0=3\nc1=2\nlang=fr\nm.w:casa|n=1\n";
        let b = "c0=3\nlang=fr\nm.w:casa|n=2\n";
        let stored = merge(start, b, a);
        assert_eq!(stored, "c0=3\nc1=2\nlang=fr\nm.w:casa|n=2\n");
        let b2 = "c0=3\nlang=es\nm.w:casa|n=2\n";
        let stored = merge(b, b2, &stored);
        assert_eq!(stored, "c0=3\nc1=2\nlang=es\nm.w:casa|n=2\n");
        // Tab A goes on: B's word and setting stay.
        let a2 = "c0=3\nc1=2\nc2=1\nlang=fr\nm.w:casa|n=1\n";
        assert_eq!(merge(a, a2, &stored), "c0=3\nc1=2\nc2=1\nlang=es\nm.w:casa|n=2\n");
    }

    #[test]
    fn a_level_won_in_both_tabs_keeps_its_best() {
        assert_eq!(merge("", "c4=1\n", "c4=3\n"), "c4=3\n");
        assert_eq!(merge("", "c4=3\n", "c4=1\n"), "c4=3\n");
        assert_eq!(merge("course=es\n", "course=fr\n", "course=es\n"), "course=fr\n");
    }
}
