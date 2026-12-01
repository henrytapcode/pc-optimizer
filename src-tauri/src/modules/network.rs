use crate::models::WidgetSnapshot;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Debug, Clone, Copy)]
struct NetSample {
    at: Instant,
    in_octets: u64,
    out_octets: u64,
}

static LAST_NET_SAMPLE: OnceLock<Mutex<Option<NetSample>>> = OnceLock::new();

fn compute_rate_bytes_per_sec(prev: u64, curr: u64, elapsed_secs: f64) -> u64 {
    if !elapsed_secs.is_finite() || elapsed_secs < 0.05 {
        return 0;
    }
    let delta = curr.saturating_sub(prev);
    let rate = (delta as f64) / elapsed_secs;
    if !rate.is_finite() || rate <= 0.0 {
        return 0;
    }
    rate.round() as u64
}

pub fn sample_network_rates() -> (u64, u64) {
    let Some((in_octets, out_octets)) = read_total_octets() else {
        return (0, 0);
    };

    let mutex = LAST_NET_SAMPLE.get_or_init(|| Mutex::new(None));
    let mut guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();

    let rates = match *guard {
        Some(prev) => {
            let elapsed_secs = now.saturating_duration_since(prev.at).as_secs_f64();
            let down = compute_rate_bytes_per_sec(prev.in_octets, in_octets, elapsed_secs);
            let up = compute_rate_bytes_per_sec(prev.out_octets, out_octets, elapsed_secs);
            (down, up)
        }
        None => (0, 0),
    };

    *guard = Some(NetSample {
        at: now,
        in_octets,
        out_octets,
    });

    rates
}

pub fn get_widget_snapshot() -> WidgetSnapshot {
    let sys = crate::modules::ram::get_system_snapshot();
    let (net_down_bytes_per_sec, net_up_bytes_per_sec) = sample_network_rates();
    WidgetSnapshot {
        memory_usage_pct: sys.memory_usage_pct,
        cpu_usage_pct: sys.cpu_usage_pct,
        net_down_bytes_per_sec,
        net_up_bytes_per_sec,
        is_fullscreen: sys.is_fullscreen,
    }
}

#[cfg(windows)]
fn read_total_octets() -> Option<(u64, u64)> {
    win32::read_total_octets()
}

#[cfg(not(windows))]
fn read_total_octets() -> Option<(u64, u64)> {
    None
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;

    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const IF_TYPE_TUNNEL: u32 = 131;

    struct MibTableGuard(*mut MIB_IF_TABLE2);

    impl Drop for MibTableGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    FreeMibTable(self.0 as *const c_void);
                }
            }
        }
    }

    pub fn read_total_octets() -> Option<(u64, u64)> {
        let mut table_ptr: *mut MIB_IF_TABLE2 = null_mut();
        let status = unsafe { GetIfTable2(&mut table_ptr) };
        if status != 0 || table_ptr.is_null() {
            return None;
        }
        let _guard = MibTableGuard(table_ptr);

        let rows: &[MIB_IF_ROW2] = unsafe {
            std::slice::from_raw_parts(
                (*table_ptr).Table.as_ptr(),
                (*table_ptr).NumEntries as usize,
            )
        };

        let mut total_in = 0u64;
        let mut total_out = 0u64;
        for row in rows {
            if row.OperStatus == IfOperStatusUp
                && row.Type != IF_TYPE_SOFTWARE_LOOPBACK
                && row.Type != IF_TYPE_TUNNEL
            {
                total_in = total_in.saturating_add(row.InOctets);
                total_out = total_out.saturating_add(row.OutOctets);
            }
        }

        Some((total_in, total_out))
    }
}

#[cfg(test)]
mod tests {
    use super::compute_rate_bytes_per_sec;

    #[test]
    fn normal_throughput_computes_bytes_per_sec() {
        assert_eq!(compute_rate_bytes_per_sec(1_000, 3_500, 2.0), 1_250);
        assert_eq!(compute_rate_bytes_per_sec(0, 1024, 0.5), 2_048);
    }

    #[test]
    fn counter_reset_or_underflow_returns_zero() {
        assert_eq!(compute_rate_bytes_per_sec(5_000, 1_200, 1.0), 0);
        assert_eq!(compute_rate_bytes_per_sec(u64::MAX, 10, 1.0), 0);
    }

    #[test]
    fn tiny_zero_or_invalid_elapsed_returns_zero() {
        assert_eq!(compute_rate_bytes_per_sec(1_000, 5_000, 0.0), 0);
        assert_eq!(compute_rate_bytes_per_sec(1_000, 5_000, 0.049), 0);
        assert_eq!(compute_rate_bytes_per_sec(1_000, 5_000, -1.0), 0);
        assert_eq!(compute_rate_bytes_per_sec(1_000, 5_000, f64::NAN), 0);
        assert_eq!(compute_rate_bytes_per_sec(1_000, 5_000, f64::INFINITY), 0);
    }
}
