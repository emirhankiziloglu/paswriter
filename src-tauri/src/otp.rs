//! RFC 6238 TOTP (SHA1/SHA256/SHA512), base32 secrets and otpauth:// URIs.

use hmac::{Hmac, Mac};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Algo {
    Sha1,
    Sha256,
    Sha512,
}

#[derive(Debug, PartialEq, Eq)]
struct TotpSpec {
    secret: Vec<u8>,
    algo: Algo,
    digits: u32,
    period: u64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TotpCode {
    pub code: String,
    pub remaining: u64,
    pub period: u64,
}

fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf: u64 = 0;
    let mut bits = 0u32;
    for c in s.chars() {
        let v = match c.to_ascii_uppercase() {
            'A'..='Z' => c.to_ascii_uppercase() as u64 - 'A' as u64,
            '2'..='7' => c as u64 - '2' as u64 + 26,
            ' ' | '-' | '=' => continue,
            _ => return None,
        };
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn pct_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| (b as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse(input: &str) -> Option<TotpSpec> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    let mut spec = TotpSpec { secret: Vec::new(), algo: Algo::Sha1, digits: 6, period: 30 };
    if let Some(rest) = input.strip_prefix("otpauth://") {
        let query = rest.split_once('?')?.1;
        for pair in query.split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let v = pct_decode(v);
            match k.to_ascii_lowercase().as_str() {
                "secret" => spec.secret = base32_decode(&v)?,
                "algorithm" => {
                    spec.algo = match v.to_ascii_uppercase().as_str() {
                        "SHA256" => Algo::Sha256,
                        "SHA512" => Algo::Sha512,
                        _ => Algo::Sha1,
                    }
                }
                "digits" => spec.digits = v.parse().ok().filter(|d| (6..=8).contains(d))?,
                "period" => spec.period = v.parse().ok().filter(|p| *p > 0)?,
                _ => {}
            }
        }
        if spec.secret.is_empty() {
            return None;
        }
    } else {
        spec.secret = base32_decode(input)?;
    }
    Some(spec)
}

fn hmac_digest(algo: Algo, key: &[u8], msg: &[u8]) -> Vec<u8> {
    macro_rules! run {
        ($t:ty) => {{
            let mut m = <Hmac<$t> as Mac>::new_from_slice(key).expect("hmac accepts any key");
            m.update(msg);
            m.finalize().into_bytes().to_vec()
        }};
    }
    match algo {
        Algo::Sha1 => run!(sha1::Sha1),
        Algo::Sha256 => run!(sha2::Sha256),
        Algo::Sha512 => run!(sha2::Sha512),
    }
}

fn hotp(spec: &TotpSpec, counter: u64) -> String {
    let d = hmac_digest(spec.algo, &spec.secret, &counter.to_be_bytes());
    let off = (d[d.len() - 1] & 0x0f) as usize;
    let bin = ((d[off] as u32 & 0x7f) << 24) | ((d[off + 1] as u32) << 16) | ((d[off + 2] as u32) << 8) | d[off + 3] as u32;
    let modulo = 10u32.pow(spec.digits);
    format!("{:0width$}", bin % modulo, width = spec.digits as usize)
}

pub fn is_valid(input: &str) -> bool {
    parse(input).is_some()
}

pub fn generate_at(input: &str, unix_secs: u64) -> Option<TotpCode> {
    let spec = parse(input)?;
    let code = hotp(&spec, unix_secs / spec.period);
    Some(TotpCode { code, remaining: spec.period - unix_secs % spec.period, period: spec.period })
}

pub fn generate(input: &str) -> Option<TotpCode> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    generate_at(input, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6238 test vectors (secret "12345678901234567890" in base32).
    const SHA1_SECRET: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn rfc6238_sha1() {
        let uri = format!("otpauth://totp/x?secret={SHA1_SECRET}&digits=8");
        assert_eq!(generate_at(&uri, 59).unwrap().code, "94287082");
        assert_eq!(generate_at(&uri, 1111111109).unwrap().code, "07081804");
        assert_eq!(generate_at(&uri, 20000000000).unwrap().code, "65353130");
    }

    #[test]
    fn rfc6238_sha256() {
        // "12345678901234567890123456789012"
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZA";
        let uri = format!("otpauth://totp/x?secret={secret}&digits=8&algorithm=SHA256");
        assert_eq!(generate_at(&uri, 59).unwrap().code, "46119246");
    }

    #[test]
    fn malformed_percent_escape_does_not_panic() {
        assert!(!is_valid("otpauth://totp/x?secret=%Aé"));
        assert!(is_valid("otpauth://totp/a%20b?secret=GEZDGNBVGY3TQOJQ&issuer=%C3%A7"));
    }

    #[test]
    fn plain_base32_with_spaces() {
        assert!(generate_at("gezd gnbv gy3t qojq", 0).is_some());
        assert!(!is_valid("not base32 !!"));
    }
}
