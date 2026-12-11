//! Minimal SNTP client (RFC 4330) over plain UDP. No external dependencies.

use chrono::Utc;
use std::net::{ToSocketAddrs, UdpSocket};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NtpResult {
    pub offset_ms: i64,
    pub delay_ms: i64,
}

/// Round trips above this are too noisy to trust for a clock correction.
pub const MAX_ACCEPTABLE_DELAY_MS: i64 = 500;

/// Seconds since the Unix epoch from an 8-byte NTP timestamp.
fn ntp_timestamp(bytes: &[u8]) -> Option<f64> {
    if bytes.len() < 8 {
        return None;
    }
    let secs = u32::from_be_bytes(bytes[0..4].try_into().ok()?) as f64;
    let frac = u32::from_be_bytes(bytes[4..8].try_into().ok()?) as f64 / 4_294_967_296.0;
    let unix = secs + frac - 2_208_988_800.0;
    if unix <= 0.0 {
        None
    } else {
        Some(unix)
    }
}

fn now_secs() -> f64 {
    let now = Utc::now();
    now.timestamp() as f64 + f64::from(now.timestamp_subsec_nanos()) / 1e9
}

/// Queries one server. Returns the estimated local-clock offset.
pub fn query(server: &str) -> Result<NtpResult, String> {
    let addr = (server, 123u16)
        .to_socket_addrs()
        .map_err(|e| format!("resolve {server}: {e}"))?
        .next()
        .ok_or_else(|| format!("no address for {server}"))?;

    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    sock.connect(addr).map_err(|e| e.to_string())?;
    sock.set_read_timeout(Some(Duration::from_secs(3))).ok();

    let mut request = [0u8; 48];
    request[0] = 0x23; // leap 0, version 4, mode 3 (client)

    let t1 = now_secs();
    sock.send(&request).map_err(|e| e.to_string())?;

    let mut response = [0u8; 48];
    let read = sock.recv(&mut response).map_err(|e| e.to_string())?;
    let t4 = now_secs();

    if read < 48 {
        return Err("short reply".to_owned());
    }
    if response[1] == 0 {
        return Err("server rejected request".to_owned());
    }

    let t2 = ntp_timestamp(&response[32..40]).ok_or("bad receive timestamp")?;
    let t3 = ntp_timestamp(&response[40..48]).ok_or("bad transmit timestamp")?;

    Ok(sample_from_times(t1, t2, t3, t4))
}

/// RFC 4330 offset and round-trip delay from the four timestamps, in seconds.
fn sample_from_times(t1: f64, t2: f64, t3: f64, t4: f64) -> NtpResult {
    let offset = ((t2 - t1) + (t3 - t4)) / 2.0;
    let delay = (t4 - t1) - (t3 - t2);
    NtpResult {
        offset_ms: (offset * 1000.0).round() as i64,
        delay_ms: (delay * 1000.0).round() as i64,
    }
}

/// Drops slow or implausible samples and keeps the lowest-delay one.
pub fn select_best_sample(samples: &[NtpResult]) -> Option<NtpResult> {
    samples
        .iter()
        .filter(|s| s.delay_ms <= MAX_ACCEPTABLE_DELAY_MS && s.offset_ms.abs() <= 60_000)
        .min_by_key(|s| s.delay_ms)
        .cloned()
}

/// Takes up to three samples across the configured servers and keeps the best.
pub fn query_any(servers: &[&str]) -> Result<NtpResult, String> {
    let mut samples = Vec::new();
    let mut last_error = None;
    for server in servers.iter().take(3) {
        match query(server) {
            Ok(result) => samples.push(result),
            Err(err) => last_error = Some(err),
        }
    }
    if let Some(best) = select_best_sample(&samples) {
        return Ok(best);
    }
    Err(last_error.unwrap_or_else(|| "no acceptable NTP sample".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_local_clock_yields_negative_offset() {
        // t1..t4 describe a local clock one second ahead of the server.
        let sample = sample_from_times(1001.0, 1000.5, 1000.5, 1002.0);
        assert_eq!(sample.offset_ms, -1000);
        assert_eq!(sample.delay_ms, 1000);
    }

    #[test]
    fn symmetric_round_trip_yields_zero_offset() {
        let sample = sample_from_times(1000.0, 1000.1, 1000.1, 1000.2);
        assert_eq!(sample.offset_ms, 0);
        assert_eq!(sample.delay_ms, 200);
    }

    #[test]
    fn select_best_sample_rejects_slow_and_keeps_lowest_delay() {
        let samples = [
            NtpResult {
                offset_ms: 10,
                delay_ms: MAX_ACCEPTABLE_DELAY_MS + 100,
            },
            NtpResult {
                offset_ms: 30,
                delay_ms: 120,
            },
            NtpResult {
                offset_ms: -20,
                delay_ms: 40,
            },
            NtpResult {
                offset_ms: 70_000,
                delay_ms: 20,
            },
        ];
        let best = select_best_sample(&samples).unwrap();
        assert_eq!(best.offset_ms, -20);
        assert_eq!(best.delay_ms, 40);
    }

    #[test]
    fn select_best_sample_returns_none_without_acceptable_samples() {
        let samples = [NtpResult {
            offset_ms: 0,
            delay_ms: MAX_ACCEPTABLE_DELAY_MS + 1,
        }];
        assert!(select_best_sample(&samples).is_none());
        assert!(select_best_sample(&[]).is_none());
    }

    #[test]
    #[ignore = "requires network access"]
    fn sntp_reaches_a_public_server() {
        let result = super::query("time.cloudflare.com");
        assert!(result.is_ok(), "{result:?}");
        let reply = result.unwrap();
        eprintln!(
            "NTP: offset_ms={} delay_ms={}",
            reply.offset_ms, reply.delay_ms
        );
        assert!(reply.offset_ms.abs() < 60_000, "implausible gap: {reply:?}");
        assert!(
            reply.delay_ms < MAX_ACCEPTABLE_DELAY_MS,
            "slow round trip: {reply:?}"
        );
    }
}
