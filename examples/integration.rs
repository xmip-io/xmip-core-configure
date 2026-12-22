//! Offline Integration promotion for source-controlled build pipelines.
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    xmip_core_configure::dependency::package::stage(&args)
}
