//! Refresh tokens in the OS secret store (Windows Credential Manager, or the
//! Secret Service on Linux). Windows limits one credential to 2560 bytes and
//! refresh tokens can be longer, so values are split across numbered entries.

use keyring::Entry;

const SERVICE: &str = "TenantToolkit";
const CHUNK: usize = 1000; // characters per entry (stored as UTF-16 on Windows)

fn entry(name: &str) -> Result<Entry, String> {
    Entry::new(SERVICE, name).map_err(|e| e.to_string())
}

pub fn save(key: &str, secret: &str) -> Result<(), String> {
    delete(key);
    let chars: Vec<char> = secret.chars().collect();
    let chunks: Vec<String> = chars.chunks(CHUNK).map(|c| c.iter().collect()).collect();
    for (i, c) in chunks.iter().enumerate() {
        entry(&format!("{key}#{i}"))?.set_password(c).map_err(|e| e.to_string())?;
    }
    entry(&format!("{key}#n"))?
        .set_password(&chunks.len().to_string())
        .map_err(|e| e.to_string())
}

pub fn load(key: &str) -> Option<String> {
    let n: usize = entry(&format!("{key}#n")).ok()?.get_password().ok()?.parse().ok()?;
    let mut out = String::new();
    for i in 0..n {
        out.push_str(&entry(&format!("{key}#{i}")).ok()?.get_password().ok()?);
    }
    (!out.is_empty()).then_some(out)
}

pub fn delete(key: &str) {
    let n: usize = entry(&format!("{key}#n"))
        .ok()
        .and_then(|e| e.get_password().ok())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    for i in 0..n.max(4) {
        if let Ok(e) = entry(&format!("{key}#{i}")) {
            let _ = e.delete_credential();
        }
    }
    if let Ok(e) = entry(&format!("{key}#n")) {
        let _ = e.delete_credential();
    }
}

pub fn graph_key(profile_id: &str) -> String {
    format!("{profile_id}:graph")
}

pub fn exo_key(profile_id: &str) -> String {
    format!("{profile_id}:exo")
}

#[cfg(test)]
mod tests {
    /// Round-trips a token longer than one Credential Manager entry can hold.
    #[test]
    fn long_secret_round_trip() {
        let key = "selftest:graph";
        let secret: String = (0..3100).map(|i| (b'a' + (i % 26) as u8) as char).collect();
        super::save(key, &secret).expect("save");
        assert_eq!(super::load(key).as_deref(), Some(secret.as_str()));
        super::delete(key);
        assert!(super::load(key).is_none());
    }
}
