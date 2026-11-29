use customhash::{Config, hash_text};
use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

const SAMPLE_DURATION: Duration = Duration::from_millis(200);

fn measure(text: &str, config: &Config) -> f64 {
    let start = Instant::now();
    let mut operations = 0;
    let elapsed = loop {
        let result = hash_text(black_box(text), black_box(config)).expect("valid benchmark input");
        black_box(result.as_bytes());
        operations += 1;
        let elapsed = start.elapsed();
        if elapsed >= SAMPLE_DURATION {
            break elapsed;
        }
    };
    elapsed.as_secs_f64() * 1e9 / f64::from(operations)
}

fn compiler_version() -> String {
    let executable = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    Command::new(executable)
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map_or_else(
            || "unknown rustc version".to_owned(),
            |output| String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        )
}

#[cfg(windows)]
fn cpu_model() -> Option<String> {
    let output = Command::new("reg")
        .args([
            "query",
            r"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "/v",
            "ProcessorNameString",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return std::env::var("PROCESSOR_IDENTIFIER").ok();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (_, model) = text.split_once("REG_SZ")?;
    Some(model.trim().to_owned())
}

#[cfg(not(windows))]
fn cpu_model() -> Option<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == "model name").then(|| value.trim().to_owned())
    })
}

fn main() {
    println!("{}", compiler_version());
    println!(
        "System: {} {} | CPU: {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        cpu_model().as_deref().unwrap_or("unknown CPU model")
    );
    println!("{:>10} {:>16} {:>14}", "Bytes", "Median ns/op", "MiB/s");
    let config = Config::default();
    for bytes in [32, 4 * 1024, 1024 * 1024] {
        let text = "a".repeat(bytes);
        measure(&text, &config);
        let mut samples: [f64; 7] = std::array::from_fn(|_| measure(&text, &config));
        samples.sort_by(f64::total_cmp);
        let median = samples[samples.len() / 2];
        let throughput = bytes as f64 / (1024.0 * 1024.0) * 1e9 / median;
        println!("{bytes:>10} {median:>16.1} {throughput:>14.3}");
    }
}
