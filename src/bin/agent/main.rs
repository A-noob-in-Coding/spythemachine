use std::net::UdpSocket;
use std::time::Duration;

use crate::{cpu::CPUInfo, memory::MemoryInfo};

mod cpu;
mod memory;

fn main() {
    let target = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:9000".to_string());
    let socket = UdpSocket::bind("0.0.0.0:0").expect("Failed to bind agent socket");

    let mut memory_info: MemoryInfo = MemoryInfo::new();
    let mut cpu_info = CPUInfo::new();
    // CPU usage needs two samples, so take the first one before the loop.
    if let Err(e) = cpu::collect_cpu_info(&mut cpu_info) {
        eprintln!("Failed to collect stats: {e}");
    }

    // The client lists hosts by this name; if empty it falls back to the IP.
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let host = host.trim();

    println!("Sending stats to {target}");

    loop {
        std::thread::sleep(Duration::from_secs(2));

        if let Err(e) = memory::collect_memory(&mut memory_info)
            .and_then(|()| cpu::collect_cpu_info(&mut cpu_info))
        {
            eprintln!("Failed to collect stats: {e}");
            continue;
        }

        let message = format!(
            "Host: {host}\nTotal RAM: {} MB\nUsed RAM: {} MB\nTotal Swap: {} MB\nUsed Swap: {} MB\nCached: {} MB\nCPU Usage: {:.2}%",
            memory_info.total_mem,
            memory_info.used_mem,
            memory_info.total_swap,
            memory_info.used_swap,
            memory_info.cached_mem,
            cpu_info.cpu_stat,
        );

        if let Err(e) = socket.send_to(message.as_bytes(), &target) {
            eprintln!("Failed to send stats: {e}");
        }
    }
}
