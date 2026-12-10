mod stats;

fn main() {
    let info = stats::collect_memory();

    println!("Total RAM: {} MB", info.total_mem);
    println!("Used RAM: {} MB", info.used_mem);

    println!("Total Swap: {} MB", info.total_swap);
    println!("Used Swap: {} MB", info.used_swap);

    println!("Cached: {} MB", info.cached_mem);
}
