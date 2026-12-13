//! Encrypted backup export/import and CSV import.

use crate::error::{AppError, AppResult};
use crate::model::*;
use crate::vault::{self, Envelope};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
    pub bindings: usize,
}

pub fn export_backup(data: &VaultData, password: &str, path: &Path) -> AppResult<()> {
    if password.chars().count() < 8 {
        return Err(AppError::Other("Yedek şifresi en az 8 karakter olmalı".into()));
    }
    let payload = VaultData {
        entries: data.entries.clone(),
        bindings: data.bindings.clone(),
        settings: data.settings.clone(),
        activity: Vec::new(),
    };
    let (mut env, dek) = Envelope::create(password, vault::DEFAULT_KDF)?;
    env.encrypt(&dek, &payload)?;
    std::fs::write(path, env.to_bytes())?;
    Ok(())
}

pub fn read_backup(path: &Path, password: &str) -> AppResult<VaultData> {
    let env = Envelope::parse(&std::fs::read(path)?)?;
    let dek = env.unwrap_dek(password)?.ok_or(AppError::WrongPassword)?;
    env.decrypt(&dek)
}

/// Merges a backup: new ids are added, existing ids keep the most recently updated copy.
pub fn merge(into: &mut VaultData, from: VaultData) -> ImportReport {
    let mut r = ImportReport::default();
    for e in from.entries {
        match into.entries.iter_mut().find(|x| x.id == e.id) {
            Some(x) if e.updated > x.updated => {
                *x = e;
                r.updated += 1;
            }
            Some(_) => r.skipped += 1,
            None => {
                into.entries.push(e);
                r.added += 1;
            }
        }
    }
    for b in from.bindings {
        if !into.bindings.iter().any(|x| x.id == b.id) {
            // Imported shortcuts start disabled to avoid surprise conflicts.
            into.bindings.push(Binding { enabled: false, ..b });
            r.bindings += 1;
        }
    }
    r
}

fn col(headers: &csv::StringRecord, names: &[&str]) -> Option<usize> {
    headers.iter().position(|h| {
        let h = h.trim().trim_start_matches('\u{feff}').to_ascii_lowercase();
        names.iter().any(|n| h == *n)
    })
}

/// Imports Chrome/Edge/Firefox/Bitwarden/1Password/KeePass style CSV exports.
pub fn import_csv(into: &mut VaultData, path: &Path) -> AppResult<ImportReport> {
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_path(path).map_err(|e| AppError::Other(e.to_string()))?;
    let headers = rdr.headers().map_err(|e| AppError::Other(e.to_string()))?.clone();
    let c_title = col(&headers, &["name", "title", "account", "entry"]);
    let c_url = col(&headers, &["url", "login_uri", "website", "web site", "origin"]);
    let c_user = col(&headers, &["username", "login_username", "login", "user name", "user", "email"]);
    let c_pass = col(&headers, &["password", "login_password"]);
    let c_notes = col(&headers, &["note", "notes", "extra", "comments"]);
    let c_totp = col(&headers, &["totp", "login_totp", "otpauth", "otp"]);
    let c_pass = c_pass.ok_or_else(|| AppError::Other("CSV'de 'password' sütunu bulunamadı".into()))?;
    let mut r = ImportReport::default();
    for rec in rdr.records() {
        let rec = match rec {
            Ok(r) => r,
            Err(_) => {
                r.skipped += 1;
                continue;
            }
        };
        let get = |c: Option<usize>| c.and_then(|i| rec.get(i)).unwrap_or("").trim().to_string();
        let password = get(Some(c_pass));
        if password.is_empty() {
            r.skipped += 1;
            continue;
        }
        let url = get(c_url);
        let mut title = get(c_title);
        if title.is_empty() {
            title = url
                .split("://")
                .last()
                .unwrap_or("")
                .split('/')
                .next()
                .unwrap_or("İçe aktarılan")
                .to_string();
        }
        let username = get(c_user);
        if into.entries.iter().any(|e| e.title == title && e.username == username && e.password.as_str() == password) {
            r.skipped += 1;
            continue;
        }
        let t = now();
        into.entries.push(Entry {
            id: new_id(),
            title,
            username,
            password: Secret(password),
            url,
            notes: Secret(get(c_notes)),
            totp: Secret(get(c_totp)),
            tags: vec!["içe-aktarım".into()],
            created: t,
            updated: t,
            ..Default::default()
        });
        r.added += 1;
    }
    Ok(r)
}
