#[cfg(windows)]
fn main() -> exbooster_core::Result<()> {
    let profile = exbooster_core::hardware::detect(&exbooster_core::os::windows::WindowsOs)?;
    println!("{}", serde_json::to_string_pretty(&profile)?);
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("profile example is Windows-only");
}
