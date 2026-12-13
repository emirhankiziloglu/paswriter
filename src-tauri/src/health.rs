//! Local password health audit. Runs entirely in Rust; only findings reach the UI.

use crate::model::{Entry, VaultData};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Very common passwords and patterns (lower-cased). Not exhaustive: a quick local check.
const COMMON: &[&str] = &[
    "123456", "123456789", "12345678", "12345", "1234567", "1234567890", "111111", "000000", "123123", "654321",
    "password", "password1", "passw0rd", "p@ssw0rd", "p@ssword", "qwerty", "qwerty123", "qwertyuiop", "asdfgh",
    "abc123", "iloveyou", "admin", "admin123", "root", "welcome", "letmein", "monkey", "dragon", "football",
    "baseball", "sunshine", "princess", "master", "shadow", "superman", "trustno1", "login", "starwars",
    "sifre", "şifre", "sifre123", "parola", "parola123", "galatasaray", "fenerbahce", "besiktas", "trabzonspor",
    "ankara", "istanbul", "turkiye", "türkiye", "asdasd", "qweqwe", "zxcvbnm", "1q2w3e4r", "1qaz2wsx", "aa123456",
];

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HealthItem {
    pub id: String,
    pub title: String,
    pub username: String,
    pub bits: u32,
    /// "weak" | "common" | "reused" | "old" | "empty"
    pub issues: Vec<&'static str>,
    pub reused_with: usize,
    pub updated: i64,
}

/// Same estimate the UI uses: pool size × effective length, penalising repeats.
pub fn estimate_bits(pw: &str) -> u32 {
    if pw.is_empty() {
        return 0;
    }
    let has = |f: &dyn Fn(char) -> bool| pw.chars().any(f);
    let mut pool = 0u32;
    if has(&|c| c.is_lowercase()) {
        pool += 26;
    }
    if has(&|c| c.is_uppercase()) {
        pool += 26;
    }
    if has(&|c| c.is_ascii_digit()) {
        pool += 10;
    }
    if has(&|c| !c.is_alphanumeric()) {
        pool += 30;
    }
    let len = pw.chars().count();
    let unique = pw.chars().collect::<std::collections::HashSet<_>>().len();
    let effective = len.min(unique * 2) as f64;
    (effective * (pool.max(2) as f64).log2()).round() as u32
}

fn is_common(pw: &str) -> bool {
    let lower = pw.to_lowercase();
    // Strip trailing digits/symbols people append ("Galatasaray1905!").
    let core = lower.trim_end_matches(|c: char| c.is_ascii_digit() || "!.?*@#".contains(c));
    COMMON.iter().any(|c| *c == lower || (!core.is_empty() && *c == core))
}

fn fingerprint(e: &Entry) -> [u8; 32] {
    Sha256::digest(e.password.as_str().as_bytes()).into()
}

pub fn audit(d: &VaultData, now_ms: i64) -> Vec<HealthItem> {
    let mut groups: HashMap<[u8; 32], usize> = HashMap::new();
    for e in d.entries.iter().filter(|e| !e.password.is_empty()) {
        *groups.entry(fingerprint(e)).or_default() += 1;
    }
    let year = 365 * 86_400_000i64;
    d.entries
        .iter()
        .map(|e| {
            let pw = e.password.as_str();
            let bits = estimate_bits(pw);
            let mut issues = Vec::new();
            let mut reused_with = 0;
            if pw.is_empty() {
                issues.push("empty");
            } else {
                if is_common(pw) {
                    issues.push("common");
                } else if bits < 50 {
                    issues.push("weak");
                }
                reused_with = groups.get(&fingerprint(e)).copied().unwrap_or(1) - 1;
                if reused_with > 0 {
                    issues.push("reused");
                }
                let changed = if e.updated > 0 { e.updated } else { e.created };
                if changed > 0 && now_ms - changed > year {
                    issues.push("old");
                }
            }
            HealthItem {
                id: e.id.clone(),
                title: e.title.clone(),
                username: e.username.clone(),
                bits,
                issues,
                reused_with,
                updated: e.updated,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Secret;

    fn entry(id: &str, pw: &str, updated: i64) -> Entry {
        Entry { id: id.into(), title: id.into(), password: Secret(pw.into()), updated, ..Default::default() }
    }

    #[test]
    fn finds_weak_common_reused_old() {
        let now = 1_000 * 86_400_000i64;
        let d = VaultData {
            entries: vec![
                entry("a", "Galatasaray1905!", now),
                entry("b", "kX7#mQ2!vR9$wL4@pZ8&", now),
                entry("c", "kX7#mQ2!vR9$wL4@pZ8&", now - 400 * 86_400_000),
                entry("d", "abc", now),
                entry("e", "", now),
            ],
            ..Default::default()
        };
        let r = audit(&d, now);
        assert_eq!(r[0].issues, vec!["common"]);
        assert_eq!(r[1].issues, vec!["reused"]);
        assert_eq!(r[2].issues, vec!["reused", "old"]);
        assert_eq!(r[2].reused_with, 1);
        assert_eq!(r[3].issues, vec!["weak"]);
        assert_eq!(r[4].issues, vec!["empty"]);
        assert!(r[1].bits > 100);
    }
}
