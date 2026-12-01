#[cfg(windows)]
fn main() -> exbooster_core::Result<()> {
    use std::net::Ipv4Addr;
    use std::thread;
    use std::time::Duration;

    use exbooster_core::telemetry::windows::{capture_benchmark, Sampler};

    let ip = Ipv4Addr::new(1, 1, 1, 1);
    let mut sampler = Sampler::new()?;
    thread::sleep(Duration::from_millis(300));

    println!("--- 3 Samples ---");
    for i in 1..=3 {
        let s = sampler.sample(ip);
        println!("Sample {i}: {}", serde_json::to_string(&s)?);
        if i < 3 {
            thread::sleep(Duration::from_secs(1));
        }
    }

    println!("--- 5s Benchmark ---");
    let bench = capture_benchmark(5, ip)?;
    println!("{}", serde_json::to_string_pretty(&bench)?);
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("telemetry example is Windows-only");
}
