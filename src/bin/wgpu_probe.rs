fn main() {
    env_logger::init();
    match rust_cxxqt_wgpu_exploration::wgpu_probe::probe() {
        Ok(info) => {
            println!("wgpu probe OK: {info}");
        }
        Err(e) => {
            eprintln!("wgpu probe FAILED: {e}");
            std::process::exit(1);
        }
    }
}
