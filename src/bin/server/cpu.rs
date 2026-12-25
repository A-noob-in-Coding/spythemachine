use std::fs;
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

fn collect_cpu_stats() -> CpuStats {
    let content = fs::read_to_string("/proc/stat").expect("error reading cpu stats");
    let stats: Vec<&str> = content
        .lines()
        .next()
        .expect("CPU stats not found")
        .split_whitespace()
        .collect();

    CpuStats {
        user: stats[1].parse().expect("Invalid user stat"),
        nice: stats[2].parse().expect("Invalid nice stat"),
        system: stats[3].parse().expect("Invalid system stat"),
        idle: stats[4].parse().expect("Invalid idle stat"),
        iowait: stats[5].parse().expect("Invalid iowait stat"),
        irq: stats[6].parse().expect("Invalid irq stat"),
        softirq: stats[7].parse().expect("Invalid softirq stat"),
        steal: stats[8].parse().expect("Invalid steal stat"),
    }
}
pub fn collect_cpu_info(cpu_info: &mut CPUInfo) {
    let new_stat: CpuStats = collect_cpu_stats();
    match &cpu_info.prev {
        None => {}
        Some(prev) => calculate_stat(prev, &new_stat, &mut cpu_info.cpu_stat),
    }
    cpu_info.prev = Some(new_stat);
}

fn calculate_stat(prev: &CpuStats, curr: &CpuStats, cpu_stat: &mut f64) {
    let user = curr.user - prev.user;
    let nice = curr.nice - prev.nice;
    let system = curr.system - prev.system;
    let idle = curr.idle - prev.idle;
    let iowait = curr.iowait - prev.iowait;
    let irq = curr.irq - prev.irq;
    let softirq = curr.softirq - prev.softirq;
    let steal = curr.steal - prev.steal;

    let total_time = user + nice + system + idle + iowait + irq + softirq + steal;
    let idle_time = idle + iowait;
    let stat = ((total_time - idle_time) as f64 / total_time as f64) * 100.0;
    *cpu_stat = stat;
}
