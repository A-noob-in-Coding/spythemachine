use std::net::UdpSocket;
use std::time::Duration;

use crate::{cpu::CPUInfo, memory::MemoryInfo};

mod cpu;
mod memory;

const USAGE: &str = "Usage: agent                  send stats
       agent register --url <client:port> --token <token>";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run(),
        ["register", "--url", url, "--token", token] => register(url, token),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

fn register(url: &str, token: &str) {
    let Some((id, secret)) = token.split_once('.') else {
        eprintln!("Invalid token. Copy it from `client add <name>`.");
        std::process::exit(2);
    };
    spytheserver::write_private("agent", &format!("{url}\n{id}\n{secret}\n"), false)
        .expect("Failed to save agent config");
    println!("Registered. Start sending with: agent");
}

fn run() {
    let config = spytheserver::config_path("agent")
        .and_then(std::fs::read_to_string)
        .unwrap_or_default();
    let [target, id, secret] = config.lines().collect::<Vec<_>>()[..] else {
        eprintln!("Not registered.\n{USAGE}");
        std::process::exit(1);
    };

    let socket = UdpSocket::bind("0.0.0.0:0").expect("Failed to bind agent socket");

    let mut memory_info: MemoryInfo = MemoryInfo::new();
    let mut cpu_info = CPUInfo::new();
    // CPU usage needs two samples, so take the first one before the loop.
    if let Err(e) = cpu::collect_cpu_info(&mut cpu_info) {
        eprintln!("Failed to collect stats: {e}");
    }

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
            "Total RAM: {} MB\nUsed RAM: {} MB\nTotal Swap: {} MB\nUsed Swap: {} MB\nCached: {} MB\nCPU Usage: {:.2}%",
            memory_info.total_mem,
            memory_info.used_mem,
            memory_info.total_swap,
            memory_info.used_swap,
            memory_info.cached_mem,
            cpu_info.cpu_stat,
        );

        if let Err(e) = socket.send_to(
            spytheserver::sign(id, secret, spytheserver::now_ms(), &message).as_bytes(),
            target,
        ) {
            eprintln!("Failed to send stats: {e}");
        }
    }
}
