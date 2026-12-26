//! Offline Integration promotion for source-controlled build pipelines. It
//! carries no technology, so it refuses a design giving settings; `xmip
//! integration` carries every one and reads them.
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    xmip_core_configure::dependency::package::stage(&args, &std::collections::BTreeMap::new())
}
