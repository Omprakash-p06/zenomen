//! Windows network counters via `GetIfTable2` (IPHLPAPI).
//!
//! Sums `InOctets`/`OutOctets` over every interface except loopback
//! (`MIB_IF_TYPE_LOOPBACK`): loopback traffic is local IPC, not wire
//! throughput. Virtual adapters (Hyper-V, WSL, VPN tunnels) are included —
//! their traffic does cross the host stack — the same convention as the Linux
//! `/proc/net/dev` sum.

#[cfg(target_os = "windows")]
use windows_sys::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, MIB_IF_TABLE2, MIB_IF_TYPE_LOOPBACK,
};

/// Sum cumulative receive/transmit octets over all non-loopback interfaces,
/// or `None` when the IP Helper call fails.
pub fn read_network_counters() -> Option<(u64, u64)> {
    #[cfg(target_os = "windows")]
    {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        // SAFETY: `GetIfTable2` allocates the table and writes its pointer to
        // `table`; the allocation is released with `FreeMibTable` below.
        let rc = unsafe { GetIfTable2(&mut table) };
        if rc != 0 || table.is_null() {
            return None;
        }

        // SAFETY: `table` is a valid MIB_IF_TABLE2 whose flexible `Table`
        // array holds `NumEntries` rows; it stays alive until FreeMibTable.
        let (rx_total, tx_total) = unsafe {
            let entries = (*table).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), entries);
            rows.iter().fold((0u64, 0u64), |(rx, tx), row| {
                if row.Type == MIB_IF_TYPE_LOOPBACK {
                    (rx, tx)
                } else {
                    (
                        rx.saturating_add(row.InOctets),
                        tx.saturating_add(row.OutOctets),
                    )
                }
            })
        };

        // SAFETY: `table` was allocated by `GetIfTable2` and has not been freed.
        unsafe {
            FreeMibTable(table as *const std::ffi::c_void);
        }
        Some((rx_total, tx_total))
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}
