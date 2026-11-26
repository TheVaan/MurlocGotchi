use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    println!("cargo:rustc-link-arg=-Tlinkall.x");

    // Start time for an RTC that has lost its time (seconds since the Unix epoch, UTC).
    // The flash script passes `MG_BUILD_UNIX=$(date +%s)` so the value is the moment of
    // flashing; without it the moment of the build is used.
    println!("cargo:rerun-if-env-changed=MG_BUILD_UNIX");
    let unix = std::env::var("MG_BUILD_UNIX")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        });
    println!("cargo:rustc-env=MG_BUILD_UNIX={unix}");
}
