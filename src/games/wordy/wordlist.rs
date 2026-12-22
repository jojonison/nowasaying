use std::collections::HashSet;
use std::fs;
use std::path::Path;

use laravel::str;

pub trait Wordlist: Send + Sync {
    fn contains(&self, word: &str) -> bool;
    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub trait RackGenerator: Send + Sync {
    fn generate(&self, size: usize) -> Vec<char>;
}

pub struct WordlistService {
    words: HashSet<String>,
}

impl WordlistService {
    pub fn from_words<I, S>(words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut set = HashSet::new();
        for raw in words {
            if let Some(normalized) = normalize_word(raw.as_ref()) {
                set.insert(normalized);
            }
        }
        Self { words: set }
    }

    pub fn load_from_dir(dir: impl AsRef<Path>) -> laravel::Result<Self> {
        let dir = dir.as_ref();
        let mut words = HashSet::new();

        if !dir.exists() {
            return Err(laravel::Error::msg(format!(
                "Wordy wordlists directory does not exist: {}",
                dir.display()
            )));
        }

        let mut paths = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("txt") {
                paths.push(path);
            }
        }
        paths.sort();

        for path in paths {
            let contents = fs::read_to_string(&path)?;
            for line in contents.lines() {
                if let Some(normalized) = normalize_word(line) {
                    words.insert(normalized);
                }
            }
        }

        Ok(Self { words })
    }
}

impl Wordlist for WordlistService {
    fn contains(&self, word: &str) -> bool {
        normalize_word(word).is_some_and(|w| self.words.contains(&w))
    }

    fn len(&self) -> usize {
        self.words.len()
    }
}

fn normalize_word(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

const VOWEL_WEIGHTS: &[(char, u32)] = &[('A', 9), ('E', 12), ('I', 9), ('O', 8), ('U', 4)];

const CONSONANT_WEIGHTS: &[(char, u32)] = &[
    ('B', 2),
    ('C', 2),
    ('D', 4),
    ('F', 2),
    ('G', 3),
    ('H', 2),
    ('J', 1),
    ('K', 1),
    ('L', 4),
    ('M', 2),
    ('N', 6),
    ('P', 2),
    ('Q', 1),
    ('R', 6),
    ('S', 4),
    ('T', 6),
    ('V', 2),
    ('W', 2),
    ('X', 1),
    ('Y', 2),
    ('Z', 1),
];

pub fn vowel_count_bounds(rack_size: usize) -> (usize, usize) {
    if rack_size == 17 {
        return (5, 7);
    }
    if rack_size <= 2 {
        return (rack_size.min(1), rack_size.min(1));
    }
    let min_v = ((rack_size as f32) * 5.0 / 17.0).round().max(1.0) as usize;
    let max_v = ((rack_size as f32) * 7.0 / 17.0)
        .round()
        .max(min_v as f32)
        .min((rack_size - 1) as f32) as usize;
    (min_v, max_v)
}

#[derive(Default)]
pub struct DefaultRackGenerator;

impl DefaultRackGenerator {
    pub fn new() -> Self {
        Self
    }
}

impl RackGenerator for DefaultRackGenerator {
    fn generate(&self, size: usize) -> Vec<char> {
        if size == 0 {
            return Vec::new();
        }
        let mut rng = UuidRng::new();
        let (min_v, max_v) = vowel_count_bounds(size);
        let vowel_count = min_v + rng.next_bounded(max_v - min_v + 1);
        let consonant_count = size.saturating_sub(vowel_count);

        let mut rack = Vec::with_capacity(size);
        for _ in 0..vowel_count {
            rack.push(pick_weighted(VOWEL_WEIGHTS, &mut rng));
        }
        for _ in 0..consonant_count {
            rack.push(pick_weighted(CONSONANT_WEIGHTS, &mut rng));
        }

        // Fisher-Yates shuffle so vowels and consonants are mixed uniformly.
        for i in (1..rack.len()).rev() {
            let j = rng.next_bounded(i + 1);
            rack.swap(i, j);
        }

        rack
    }
}

fn pick_weighted(weights: &[(char, u32)], rng: &mut UuidRng) -> char {
    let total: u32 = weights.iter().map(|(_, w)| *w).sum();
    let mut roll = rng.next_bounded(total as usize) as u32;
    for &(ch, weight) in weights {
        if roll < weight {
            return ch;
        }
        roll -= weight;
    }
    weights[weights.len() - 1].0
}

struct UuidRng {
    bytes: [u8; 16],
    cursor: usize,
}

impl UuidRng {
    fn new() -> Self {
        Self {
            bytes: fresh_uuid_bytes(),
            cursor: 0,
        }
    }

    fn next_u32(&mut self) -> u32 {
        let mut out = [0u8; 4];
        for slot in &mut out {
            if self.cursor >= self.bytes.len() {
                self.bytes = fresh_uuid_bytes();
                self.cursor = 0;
            }
            *slot = self.bytes[self.cursor];
            self.cursor += 1;
        }
        u32::from_le_bytes(out)
    }

    fn next_bounded(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        let bound_u32 = bound as u32;
        let threshold = bound_u32.wrapping_neg() % bound_u32;
        loop {
            let value = self.next_u32();
            if value >= threshold {
                return (value % bound_u32) as usize;
            }
        }
    }
}

fn fresh_uuid_bytes() -> [u8; 16] {
    let hex: Vec<u8> = str::uuid().as_bytes().iter().copied().filter(|b| *b != b'-').collect();
    if hex.len() >= 32 {
        let mut bytes = [0u8; 16];
        for (i, slot) in bytes.iter_mut().enumerate() {
            let hi = hex_nibble(hex[i * 2]);
            let lo = hex_nibble(hex[i * 2 + 1]);
            *slot = (hi << 4) | lo;
        }
        bytes
    } else {
        let mut bytes = [0u8; 16];
        for (i, slot) in bytes.iter_mut().enumerate() {
            *slot = hex.get(i).copied().unwrap_or(0);
        }
        bytes
    }
}

fn hex_nibble(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        b'A'..=b'F' => b - b'A' + 10,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wordlist_service_normalizes_and_skips_non_alpha() {
        let list = WordlistService::from_words(["  Apple ", "banana", "no-hyphen", "123", "", "QUIZ"]);
        assert_eq!(list.len(), 3);
        assert!(list.contains("apple"));
        assert!(list.contains("APPLE"));
        assert!(list.contains("banana"));
        assert!(list.contains("quiz"));
        assert!(!list.contains("no-hyphen"));
        assert!(!list.contains("missing"));
    }

    #[test]
    fn default_rack_generator_respects_size_and_vowel_bounds() {
        let generator = DefaultRackGenerator::new();
        for _ in 0..50 {
            let rack = generator.generate(17);
            assert_eq!(rack.len(), 17);
            let vowels = rack.iter().filter(|c| matches!(c, 'A' | 'E' | 'I' | 'O' | 'U')).count();
            assert!(
                (5..=7).contains(&vowels),
                "expected 5..=7 vowels, got {vowels} in {rack:?}"
            );
            assert!(rack.iter().all(|c| c.is_ascii_uppercase()));
        }

        let small = generator.generate(7);
        assert_eq!(small.len(), 7);
        let small_vowels = small
            .iter()
            .filter(|c| matches!(c, 'A' | 'E' | 'I' | 'O' | 'U'))
            .count();
        assert!((2..=3).contains(&small_vowels));
    }

    #[test]
    fn loads_multiple_txt_files_from_directory() {
        let dir = std::env::temp_dir().join(format!("nowasaying-wordlist-test-{}", str::uuid()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("base.txt"), "apple\npear\n").unwrap();
        fs::write(dir.join("custom.txt"), "salamat\nkumusta\n123bad\n").unwrap();
        fs::write(dir.join("ignored.md"), "shouldnotload\n").unwrap();

        let service = WordlistService::load_from_dir(&dir).unwrap();
        assert!(service.contains("apple"));
        assert!(service.contains("salamat"));
        assert!(service.contains("kumusta"));
        assert!(!service.contains("shouldnotload"));
        assert!(!service.contains("123bad"));

        let _ = fs::remove_dir_all(&dir);
    }
}
