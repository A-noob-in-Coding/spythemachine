use crate::{cpu::CPUInfo, memory::MemoryInfo};

mod cpu;
mod memory;

fn main() {
    let mut memory_info: MemoryInfo = MemoryInfo::new();
    let mut cpu_info = CPUInfo::new();

    loop {
        memory::collect_memory(&mut memory_info);
        println!("Total RAM: {} MB", memory_info.total_mem);
        println!("Used RAM: {} MB", memory_info.used_mem);
        println!("Total Swap: {} MB", memory_info.total_swap);
        println!("Used Swap: {} MB", memory_info.used_swap);
        println!("Cached: {} MB", memory_info.cached_mem);

        cpu::collect_cpu_info(&mut cpu_info);
        println!("CPU Usage: {:.2}%", cpu_info.cpu_stat);

        println!("                                 ");
        println!("---------------------------------");
        println!("                                 ");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
