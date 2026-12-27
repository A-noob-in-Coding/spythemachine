use std::{fs, io};
struct CpuStats {
    pub user: u64,
    pub nice: u64,
    pub system: u64,
    pub idle: u64,
    pub iowait: u64,
    pub irq: u64,
    pub softirq: u64,
    pub steal: u64,
}
pub struct CPUInfo {
    prev: Option<CpuStats>,
    pub cpu_stat: f64,
}

impl CPUInfo {
    pub fn new() -> Self {
        Self {
            prev: None,
            cpu_stat: 0.0,
        }
    }
}

fn collect_cpu_stats() -> io::Result<CpuStats> {
    parse_cpu_stats(&fs::read_to_string("/proc/stat")?)
}

fn parse_cpu_stats(content: &str) -> io::Result<CpuStats> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid /proc/stat");
    let mut stats = content.lines().next().ok_or_else(invalid)?.split_whitespace().skip(1);
    let mut next = || stats.next().and_then(|v| v.parse::<u64>().ok()).ok_or_else(invalid);

    Ok(CpuStats {
        user: next()?,
        nice: next()?,
        system: next()?,
        idle: next()?,
        iowait: next()?,
        irq: next()?,
        softirq: next()?,
        steal: next()?,
    })
}

pub fn collect_cpu_info(cpu_info: &mut CPUInfo) -> io::Result<()> {
    let new_stat = collect_cpu_stats()?;
    match &cpu_info.prev {
        None => {}
        Some(prev) => calculate_stat(prev, &new_stat, &mut cpu_info.cpu_stat),
    }
    cpu_info.prev = Some(new_stat);
    Ok(())
}

fn calculate_stat(prev: &CpuStats, curr: &CpuStats, cpu_stat: &mut f64) {
    let user = curr.user.saturating_sub(prev.user);
    let nice = curr.nice.saturating_sub(prev.nice);
    let system = curr.system.saturating_sub(prev.system);
    let idle = curr.idle.saturating_sub(prev.idle);
    let iowait = curr.iowait.saturating_sub(prev.iowait);
    let irq = curr.irq.saturating_sub(prev.irq);
    let softirq = curr.softirq.saturating_sub(prev.softirq);
    let steal = curr.steal.saturating_sub(prev.steal);

    let total_time = user + nice + system + idle + iowait + irq + softirq + steal;
    let idle_time = idle + iowait;
    let stat = ((total_time - idle_time) as f64 / total_time as f64) * 100.0;
    *cpu_stat = stat;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_stat_is_error_not_panic() {
        assert!(parse_cpu_stats("cpu 1 2 3 4 5 6 7 8").is_ok());
        for bad in ["", "cpu 1 2 3", "cpu 1 2 x 4 5 6 7 8"] {
            assert!(parse_cpu_stats(bad).is_err());
        }
    }
}
