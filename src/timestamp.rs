//! Free Bitcoin timestamps through public OpenTimestamps calendars.
//!
//! A SHA-256 digest is submitted to the calendars, which aggregate many digests
//! into one Bitcoin transaction (no wallet, fees or account needed). The result
//! is a standard detached `.ots` proof that anyone can check with the `ots`
//! client or at <https://opentimestamps.org>. Proofs are "pending" until the
//! calendar's transaction confirms, usually within a few hours.

use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde::Serialize;
use sha2::{Digest, Sha256};

const CALENDARS: &[&str] = &[
    "https://a.pool.opentimestamps.org",
    "https://b.pool.opentimestamps.org",
];
/// Magic bytes and version of the detached timestamp file format.
const HEADER_MAGIC: &[u8] = b"\x00OpenTimestamps\x00\x00Proof\x00\xbf\x89\xe2\xe8\x84\xe8\x92\x94";
const VERSION: u8 = 0x01;
const OP_SHA256: u8 = 0x08;
/// Marks the start of one of several alternative timestamp branches.
const FORK: u8 = 0xff;

#[derive(Clone, Debug, Serialize)]
pub struct Proof {
    pub sha256: String,
    pub calendars: Vec<String>,
    /// Detached `.ots` file contents.
    #[serde(skip)]
    pub ots: Vec<u8>,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Submits `data`'s SHA-256 digest to every reachable calendar and returns a
/// `.ots` proof covering each calendar that answered.
pub async fn stamp(client: &Client, data: &[u8]) -> Result<Proof> {
    let digest: [u8; 32] = Sha256::digest(data).into();
    let mut branches = Vec::new();
    let mut calendars = Vec::new();
    for calendar in CALENDARS {
        match submit(client, calendar, &digest).await {
            Ok(timestamp) => {
                branches.push(timestamp);
                calendars.push(calendar.to_string());
            }
            Err(error) => tracing::warn!(%calendar, %error, "timestamp calendar unavailable"),
        }
    }
    if branches.is_empty() {
        bail!("no OpenTimestamps calendar answered");
    }
    Ok(Proof {
        sha256: hex(&digest),
        calendars,
        ots: detached_file(&digest, &branches),
    })
}

async fn submit(client: &Client, calendar: &str, digest: &[u8; 32]) -> Result<Vec<u8>> {
    let response = client
        .post(format!("{calendar}/digest"))
        .header("Accept", "application/vnd.opentimestamps.v1")
        .header("User-Agent", "sfs-knowledge-assistant")
        .body(digest.to_vec())
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .with_context(|| format!("submitting digest to {calendar}"))?;
    if !response.status().is_success() {
        bail!("{calendar} returned {}", response.status());
    }
    let body = response.bytes().await?.to_vec();
    if body.is_empty() || body.len() > 10_000 {
        bail!("{calendar} returned an unexpected timestamp");
    }
    Ok(body)
}

/// Serializes a detached timestamp: header, version, the file hash operation
/// and digest, then the timestamp tree. Several calendar answers become
/// alternative branches, each but the last prefixed with a fork marker.
fn detached_file(digest: &[u8; 32], branches: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(128 + branches.iter().map(Vec::len).sum::<usize>());
    out.extend_from_slice(HEADER_MAGIC);
    out.push(VERSION);
    out.push(OP_SHA256);
    out.extend_from_slice(digest);
    for (index, branch) in branches.iter().enumerate() {
        if index + 1 < branches.len() {
            out.push(FORK);
        }
        out.extend_from_slice(branch);
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::{FORK, HEADER_MAGIC, detached_file};

    #[test]
    fn writes_header_digest_and_forked_branches() {
        let digest = [7u8; 32];
        let file = detached_file(&digest, &[vec![0xf0, 1], vec![0xf1, 2]]);
        assert!(file.starts_with(HEADER_MAGIC));
        let rest = &file[HEADER_MAGIC.len()..];
        assert_eq!(&rest[..2], &[0x01, 0x08]);
        assert_eq!(&rest[2..34], &digest);
        assert_eq!(&rest[34..], &[FORK, 0xf0, 1, 0xf1, 2]);
    }
}
