//! Typing templates: literal text plus `{TOKENS}`.
//!
//! Fields: {USER} {PASS} {TOTP} {TITLE} {URL} {NOTES} {DATE} {TIME}
//! Keys:   {TAB} {ENTER} {SPACE} {ESC} {BS} {DEL} {UP} {DOWN} {LEFT} {RIGHT}
//!         {HOME} {END} {PGUP} {PGDN} {INS} {F1}..{F24} ; optional repeat: {TAB 3}
//! Other:  {DELAY 250}  {CLEARFIELD} (Ctrl+A, Del)  {{ and }} for literal braces.

use crate::model::Entry;
use zeroize::Zeroizing;

#[derive(Debug)]
pub enum Step {
    Text(Zeroizing<String>),
    Key { vk: u16, ctrl: bool },
    Delay(u32),
}

fn key_vk(name: &str) -> Option<u16> {
    Some(match name {
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "SPACE" => 0x20,
        "ESC" | "ESCAPE" => 0x1B,
        "BS" | "BACKSPACE" => 0x08,
        "DEL" | "DELETE" => 0x2E,
        "INS" | "INSERT" => 0x2D,
        "UP" => 0x26,
        "DOWN" => 0x28,
        "LEFT" => 0x25,
        "RIGHT" => 0x27,
        "HOME" => 0x24,
        "END" => 0x23,
        "PGUP" => 0x21,
        "PGDN" => 0x22,
        f if f.starts_with('F') && f.len() <= 3 => {
            let n: u16 = f[1..].parse().ok()?;
            if (1..=24).contains(&n) {
                0x70 + n - 1
            } else {
                return None;
            }
        }
        _ => return None,
    })
}

/// Which entry fields a template needs (so the UI can warn early).
pub fn uses_entry(template: &str) -> bool {
    let up = template.to_ascii_uppercase();
    ["{USER", "{PASS", "{TOTP", "{OTP", "{TITLE", "{URL", "{NOTES"].iter().any(|t| up.contains(t))
}

pub fn validate(template: &str) -> Result<(), String> {
    let dummy = Entry::default();
    render(template, Some(&dummy), &|_| Some("000000".into())).map(|_| ())
}

/// Renders a template into typing steps.
pub fn render(
    template: &str,
    entry: Option<&Entry>,
    totp: &dyn Fn(&Entry) -> Option<String>,
) -> Result<Vec<Step>, String> {
    let mut steps: Vec<Step> = Vec::new();
    let mut text = Zeroizing::new(String::new());
    let flush = |text: &mut Zeroizing<String>, steps: &mut Vec<Step>| {
        if !text.is_empty() {
            steps.push(Step::Text(Zeroizing::new(std::mem::take(&mut **text))));
        }
    };
    let chars: Vec<char> = template.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' && chars.get(i + 1) == Some(&'{') {
            text.push('{');
            i += 2;
            continue;
        }
        if c == '}' && chars.get(i + 1) == Some(&'}') {
            text.push('}');
            i += 2;
            continue;
        }
        if c != '{' {
            text.push(c);
            i += 1;
            continue;
        }
        let end = chars[i..].iter().position(|&x| x == '}').ok_or("Kapanmamış '{' var")? + i;
        let inner: String = chars[i + 1..end].iter().collect();
        i = end + 1;
        let inner = inner.trim();
        let (name, arg) = match inner.split_once([' ', '=']) {
            Some((n, a)) => (n.trim().to_ascii_uppercase(), Some(a.trim())),
            None => (inner.to_ascii_uppercase(), None),
        };
        fn need<'a>(e: Option<&'a Entry>, name: &str) -> Result<&'a Entry, String> {
            e.ok_or(format!("{{{name}}} için bir kayıt seçilmeli"))
        }
        match name.as_str() {
            "USER" | "USERNAME" => text.push_str(&need(entry, &name)?.username),
            "PASS" | "PASSWORD" => text.push_str(need(entry, &name)?.password.as_str()),
            "TITLE" => text.push_str(&need(entry, &name)?.title),
            "URL" => text.push_str(&need(entry, &name)?.url),
            "NOTES" => text.push_str(need(entry, &name)?.notes.as_str()),
            "TOTP" | "OTP" => {
                let e = need(entry, &name)?;
                let code = totp(e).ok_or("Kayıtta geçerli bir TOTP anahtarı yok")?;
                text.push_str(&code);
            }
            "DATE" => text.push_str(&chrono::Local::now().format("%Y-%m-%d").to_string()),
            "TIME" => text.push_str(&chrono::Local::now().format("%H:%M").to_string()),
            "DELAY" | "WAIT" | "SLEEP" => {
                let ms: u32 = arg.and_then(|a| a.parse().ok()).ok_or("{DELAY ms} sayı bekler")?;
                flush(&mut text, &mut steps);
                steps.push(Step::Delay(ms.min(60_000)));
            }
            "CLEARFIELD" => {
                flush(&mut text, &mut steps);
                steps.push(Step::Key { vk: 0x41, ctrl: true });
                steps.push(Step::Key { vk: 0x2E, ctrl: false });
            }
            other => {
                let vk = key_vk(other).ok_or(format!("Bilinmeyen etiket {{{other}}}"))?;
                let n: u32 = match arg {
                    Some(a) => a.parse().map_err(|_| format!("{{{other} n}} sayı bekler"))?,
                    None => 1,
                };
                flush(&mut text, &mut steps);
                for _ in 0..n.clamp(1, 50) {
                    steps.push(Step::Key { vk, ctrl: false });
                }
            }
        }
    }
    flush(&mut text, &mut steps);
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Secret;

    fn entry() -> Entry {
        Entry { username: "emir".into(), password: Secret("p{a}ss".into()), ..Default::default() }
    }

    #[test]
    fn login_sequence() {
        let s = render("{USER}{TAB}{PASS}{ENTER}", Some(&entry()), &|_| None).unwrap();
        assert!(matches!(&s[0], Step::Text(t) if t.as_str() == "emir"));
        assert!(matches!(s[1], Step::Key { vk: 0x09, .. }));
        assert!(matches!(&s[2], Step::Text(t) if t.as_str() == "p{a}ss"));
        assert!(matches!(s[3], Step::Key { vk: 0x0D, .. }));
    }

    #[test]
    fn delays_repeats_and_escapes() {
        let s = render("a{{b}}{DELAY 300}{TAB 2}{F5}", None, &|_| None).unwrap();
        assert!(matches!(&s[0], Step::Text(t) if t.as_str() == "a{b}"));
        assert!(matches!(s[1], Step::Delay(300)));
        assert!(matches!(s[2], Step::Key { vk: 0x09, .. }));
        assert!(matches!(s[3], Step::Key { vk: 0x09, .. }));
        assert!(matches!(s[4], Step::Key { vk: 0x74, .. }));
    }

    #[test]
    fn errors() {
        assert!(render("{PASS}", None, &|_| None).is_err());
        assert!(render("{NOPE}", None, &|_| None).is_err());
        assert!(render("{TAB", None, &|_| None).is_err());
    }
}
