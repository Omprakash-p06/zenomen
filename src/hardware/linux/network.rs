//! Linux network counters from `/proc/net/dev`.
//!
//! Per-interface cumulative byte counters are summed across every interface
//! except loopback (`lo`): loopback traffic is local IPC/coop traffic, not
//! wire throughput, and counting it would inflate both directions on busy
//! machines. Virtual interfaces (bridges, tunnels, containers) are included —
//! their traffic does cross the host stack — matching what `bmon`-style sums
//! report.

/// Sum receive/transmit bytes over all non-loopback interfaces.
///
/// `/proc/net/dev` columns per interface (after the name): `rx_bytes`,
/// `rx_packets`, `rx_errs`, `rx_drop`, `rx_fifo`, `rx_frame`,
/// `rx_compressed`, `rx_multicast`, then the same eight for transmit, so
/// `tx_bytes` is the 9th field. Returns `None` when no interface parsed.
pub fn parse_net_dev(content: &str) -> Option<(u64, u64)> {
    let mut rx_total: u64 = 0;
    let mut tx_total: u64 = 0;
    let mut found = false;

    for line in content.lines() {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() || name == "lo" {
            continue;
        }
        let mut fields = rest.split_whitespace();
        let rx_bytes: u64 = match fields.next().and_then(|f| f.parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        // Skip rx_packets..rx_multicast (7 fields); the next field is tx_bytes.
        let tx_bytes: u64 = match fields.nth(7).and_then(|f| f.parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        rx_total = rx_total.saturating_add(rx_bytes);
        tx_total = tx_total.saturating_add(tx_bytes);
        found = true;
    }

    found.then_some((rx_total, tx_total))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 5000000   40000    0    0    0     0          0         0  5000000   40000    0    0    0     0       0          0
  eth0: 10000000   80000    0    0    0     0          0         0  2000000   15000    0    0    0     0       0          0
 wlan0:  3000000   30000    0    0    0     0          0         0   500000   5000    0    0    0     0       0          0
";

    #[test]
    fn sums_non_loopback_interfaces_and_skips_loopback() {
        // eth0 (10 MB rx / 2 MB tx) + wlan0 (3 MB rx / 0.5 MB tx); lo excluded.
        assert_eq!(parse_net_dev(SAMPLE), Some((13_000_000, 2_500_000)));
    }

    #[test]
    fn garbage_and_missing_interfaces_report_none() {
        assert_eq!(parse_net_dev(""), None);
        assert_eq!(parse_net_dev("not a net dev file\n"), None);
        // Loopback-only content has nothing to sum.
        assert_eq!(
            parse_net_dev("    lo: 100 10 0 0 0 0 0 0 100 10 0 0 0 0 0 0\n"),
            None
        );
    }
}
