use std::fs;

pub struct MemoryInfo {
    pub total_mem: u64,
    pub used_mem: u64,
    pub total_swap: u64,
    pub used_swap: u64,
    pub cached_mem: u64,
}

pub fn collect_memory() -> MemoryInfo {
    let contents = fs::read_to_string("/proc/meminfo").expect("Failed to read /proc/meminfo");

    let mut total_mem: u64 = 0;
    let mut available_mem: u64 = 0;
    let mut total_swap: u64 = 0;
    let mut free_swap: u64 = 0;
    let mut cached_mem: u64 = 0;

    for line in contents.lines() {
        let mut parts = line.split_whitespace();

        let key = parts.next().unwrap_or("");
        let mut value = parts
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);

        value /= 1024;

        match key {
            "MemTotal:" => total_mem = value,
            "MemAvailable:" => available_mem = value,
            "SwapTotal:" => total_swap = value,
            "SwapFree:" => free_swap = value,
            "Cached:" => cached_mem = value,
            _ => {}
        }
    }

    MemoryInfo {
        total_mem,
        used_mem: total_mem - available_mem,
        total_swap,
        used_swap: total_swap - free_swap,
        cached_mem,
    }
}

// pub fn collect_cpu() {
//     let info = fs::read_to_string("/proc/stat").expect("could not read cpu info");
// }
