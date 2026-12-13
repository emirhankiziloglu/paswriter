//! Password / passphrase generator using the OS CSPRNG with rejection sampling.

use crate::model::GeneratorOptions;
use crate::vault::random_bytes;
use serde::Serialize;

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.?/~";
const AMBIGUOUS: &str = "Il1O0o|`'\"";

// Pronounceable CVCVC words (no letters that differ between TR/US layouts).
const CONSONANTS: &[u8] = b"bdfghjklmnprstvyz";
const VOWELS: &[u8] = b"aeiou";

fn pick(set: &[u8]) -> char {
    set[uniform(set.len() as u32) as usize] as char
}

fn word() -> String {
    [pick(CONSONANTS), pick(VOWELS), pick(CONSONANTS), pick(VOWELS), pick(CONSONANTS)].iter().collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Generated {
    pub value: String,
    pub entropy_bits: f64,
}

/// Uniform integer in [0, n).
pub fn uniform(n: u32) -> u32 {
    assert!(n > 0);
    let zone = u32::MAX - (u32::MAX % n);
    loop {
        let v = u32::from_le_bytes(random_bytes::<4>());
        if v < zone {
            return v % n;
        }
    }
}

fn shuffle<T>(v: &mut [T]) {
    for i in (1..v.len()).rev() {
        let j = uniform(i as u32 + 1) as usize;
        v.swap(i, j);
    }
}

pub fn generate(o: &GeneratorOptions) -> Generated {
    if o.passphrase {
        let n = o.words.clamp(3, 12);
        let picked: Vec<String> = (0..n).map(|_| word()).collect();
        let per_word = 3.0 * (CONSONANTS.len() as f64).log2() + 2.0 * (VOWELS.len() as f64).log2();
        return Generated { value: picked.join(&o.separator), entropy_bits: n as f64 * per_word };
    }
    let filter = |set: &str| -> Vec<char> {
        set.chars().filter(|c| !(o.exclude_ambiguous && AMBIGUOUS.contains(*c))).collect()
    };
    let mut sets: Vec<Vec<char>> = Vec::new();
    if o.lower { sets.push(filter(LOWER)); }
    if o.upper { sets.push(filter(UPPER)); }
    if o.digits { sets.push(filter(DIGITS)); }
    if o.symbols { sets.push(filter(SYMBOLS)); }
    if sets.is_empty() {
        sets.push(filter(LOWER));
    }
    let len = (o.length as usize).clamp(4, 256).max(sets.len());
    let all: Vec<char> = sets.iter().flatten().copied().collect();
    // One char from every selected set, then fill and shuffle.
    let mut out: Vec<char> = sets.iter().map(|s| s[uniform(s.len() as u32) as usize]).collect();
    while out.len() < len {
        out.push(all[uniform(all.len() as u32) as usize]);
    }
    shuffle(&mut out);
    Generated { value: out.into_iter().collect(), entropy_bits: len as f64 * (all.len() as f64).log2() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_length_and_sets() {
        let o = GeneratorOptions { length: 32, symbols: false, ..Default::default() };
        let g = generate(&o);
        assert_eq!(g.value.chars().count(), 32);
        assert!(g.value.chars().all(|c| c.is_ascii_alphanumeric()));
        assert!(g.value.chars().any(|c| c.is_ascii_digit()));
    }

    #[test]
    fn passphrase() {
        let o = GeneratorOptions { passphrase: true, words: 4, ..Default::default() };
        assert_eq!(generate(&o).value.split('-').count(), 4);
    }
}
