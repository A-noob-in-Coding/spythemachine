//! Token signing and config files shared by the agent and the client.

use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn mac(secret: &str, id: &str, time: u64, body: &str) -> Hmac<Sha256> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes any key length");
    mac.update(format!("{id} {time}\n{body}").as_bytes());
    mac
}

/// Builds a packet: a `<id> <time> <mac>` line followed by the body.
pub fn sign(id: &str, secret: &str, time: u64, body: &str) -> String {
    let tag = hex(&mac(secret, id, time, body).finalize().into_bytes());
    format!("{id} {time} {tag}\n{body}")
}

pub struct Packet<'a> {
    pub id: &'a str,
    pub time: u64,
    tag: &'a str,
    pub body: &'a str,
}

impl<'a> Packet<'a> {
    pub fn parse(text: &'a str) -> Option<Self> {
        let (head, body) = text.split_once('\n')?;
        let mut parts = head.split(' ');
        Some(Packet {
            id: parts.next()?,
            time: parts.next()?.parse().ok()?,
            tag: parts.next()?,
            body,
        })
    }

    pub fn signed_with(&self, secret: &str) -> bool {
        let tag: Option<Vec<u8>> = (0..self.tag.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(self.tag.get(i..i + 2)?, 16).ok())
            .collect();
        tag.is_some_and(|tag| {
            mac(secret, self.id, self.time, self.body)
                .verify_slice(&tag)
                .is_ok()
        })
    }
}

/// `~/.config/spytheserver/<file>`
pub fn config_path(file: &str) -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    Ok(PathBuf::from(home).join(".config/spytheserver").join(file))
}

/// Writes a config file that holds secrets, readable by the owner only.
pub fn write_private(file: &str, content: &str, append: bool) -> io::Result<()> {
    let path = config_path(file)?;
    if let Some(dir) = path.parent() {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }
    OpenOptions::new()
        .write(true)
        .create(true)
        .append(append)
        .truncate(!append)
        .mode(0o600)
        .open(path)?
        .write_all(content.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_secret_and_body_verify() {
        let packet = sign("abc", "secret", 5, "CPU Usage: 1.00%");
        let parsed = Packet::parse(&packet).unwrap();
        assert!(parsed.signed_with("secret"));
        assert!(!parsed.signed_with("other"));
        let tampered = packet.replace("1.00", "9.00");
        assert!(!Packet::parse(&tampered).unwrap().signed_with("secret"));
        assert!(Packet::parse("junk").is_none());
        assert!(!Packet::parse("a 1 zz\n").unwrap().signed_with("secret"));
    }
}
