#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[global_allocator]
static ALLOC: lloyd_core::profiler::alloc::CountingAlloc = lloyd_core::profiler::alloc::CountingAlloc;

fn main() -> eframe::Result<()> {
    lloyd_core::profiler::alloc::CountingAlloc::mark_installed();
    lloyd_player::player_app::run()
}
