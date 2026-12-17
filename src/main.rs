use crate::memory::MemoryInfo;

mod memory;

fn main() {
    let mut memory_info: MemoryInfo = MemoryInfo::new();

    memory::collect_memory(&mut memory_info);

    println!("Total RAM: {} MB", memory_info.total_mem);
    println!("Used RAM: {} MB", memory_info.used_mem);

    println!("Total Swap: {} MB", memory_info.total_swap);
    println!("Used Swap: {} MB", memory_info.used_swap);

    println!("Cached: {} MB", memory_info.cached_mem);
}
