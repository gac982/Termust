#[cfg(feature = "test-hooks")]
pub(crate) fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find_map(|line| {
                let value = line.strip_prefix("VmRSS:")?;
                value.split_whitespace().next()?.parse().ok()
            })
        })
        .unwrap_or(0)
}

#[cfg(feature = "test-hooks")]
pub(crate) fn file_hash(path: &std::path::Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let bytes = std::fs::read(path).unwrap_or_default();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

#[cfg(feature = "test-hooks")]
pub(crate) fn pss_kb() -> u64 {
    let Ok(text) = std::fs::read_to_string("/proc/self/smaps_rollup") else {
        return 0;
    };
    text.lines()
        .find_map(|line| {
            let value = line.strip_prefix("Pss:")?;
            value.split_whitespace().next()?.parse().ok()
        })
        .unwrap_or(0)
}

#[cfg(feature = "test-hooks")]
pub(crate) fn cpu_percent_between(before: u64, elapsed: std::time::Duration) -> f64 {
    let seconds = elapsed.as_secs_f64().max(0.001);
    let ticks_per_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    (process_cpu_ticks().saturating_sub(before) as f64 / ticks_per_second) / seconds * 100.0
}

#[cfg(feature = "test-hooks")]
pub(crate) fn process_cpu_ticks() -> u64 {
    let Ok(text) = std::fs::read_to_string("/proc/self/stat") else {
        return 0;
    };
    let Some((_, rest)) = text.split_once(')') else {
        return 0;
    };
    let fields: Vec<&str> = rest.split_whitespace().collect();
    if fields.len() < 13 {
        return 0;
    }
    let utime: u64 = fields[11].parse().unwrap_or(0);
    let stime: u64 = fields[12].parse().unwrap_or(0);
    utime + stime
}
