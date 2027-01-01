use std::{fs, io};
pub struct MemoryInfo {
    pub total_mem: u64,
    pub used_mem: u64,
    pub total_swap: u64,
    pub used_swap: u64,
    pub cached_mem: u64,
}

impl MemoryInfo {
    pub fn new() -> Self {
        MemoryInfo {
            total_mem: 0,
            used_mem: 0,
            total_swap: 0,
            used_swap: 0,
            cached_mem: 0,
        }
    }
}

pub fn collect_memory(mem_info: &mut MemoryInfo) -> io::Result<()> {
    let contents = fs::read_to_string("/proc/meminfo")?;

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

    // Missing or unparsable values were read as 0 above.
    if total_mem == 0 || available_mem > total_mem || free_swap > total_swap {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid /proc/meminfo"));
    }

    mem_info.total_mem = total_mem;
    mem_info.used_mem = total_mem - available_mem;
    mem_info.total_swap = total_swap;
    mem_info.used_swap = total_swap - free_swap;
    mem_info.cached_mem = cached_mem;
    Ok(())
}
