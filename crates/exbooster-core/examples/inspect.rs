#[cfg(windows)]
fn main() -> exbooster_core::Result<()> {
    use exbooster_core::hardware::detect;
    use exbooster_core::os::windows::WindowsOs;
    use exbooster_core::os::OsContext;
    use exbooster_core::settings::Settings;
    use exbooster_core::snapshot::{default_dir, SnapshotStore};
    use exbooster_core::tweaks::gpu_display::{
        NV_PREFERRED_PSTATE_ID, NV_PS_SHADERDISKCACHE_MAX_SIZE_ID,
    };
    use exbooster_core::tweaks::{self, indexing, startup, TweakCtx};

    let os = WindowsOs;
    let hw = detect(&os)?;
    let store = SnapshotStore::new(default_dir());
    let settings = Settings::default();
    let ctx = TweakCtx {
        os: &os,
        store: &store,
        hw: &hw,
        settings: &settings,
    };

    println!("Elevated: {}", os.is_elevated());
    println!("--- Tweaks ---");
    for t in tweaks::all() {
        let meta = t.meta();
        let unsupported = t
            .unsupported(&ctx)
            .map(|u| u.unwrap_or("-").to_string())
            .unwrap_or_else(|e| format!("err:{e}"));
        let inspect = match t.inspect(&ctx) {
            Ok(b) => b.to_string(),
            Err(e) => format!("err:{e}"),
        };
        println!(
            "{:<26} tier={:?} smart={} guard={} inspect={}",
            meta.id,
            meta.tier,
            t.smart(&hw),
            unsupported,
            inspect
        );
    }

    println!("--- Startup ---");
    for s in startup::list(&os)? {
        println!(
            "{} | enabled={} | protected={} | {:?}",
            s.name, s.enabled, s.protected, s.source
        );
    }

    println!("--- Index Drives ---");
    for d in indexing::list_drives(&os)? {
        println!("{}: ({}) excluded={}", d.letter, d.label, d.excluded);
    }

    println!("--- NVAPI DRS (read-only) ---");
    println!(
        "PREFERRED_PSTATE (0x{:08X}) = {:?}",
        NV_PREFERRED_PSTATE_ID,
        os.nv_drs_get(NV_PREFERRED_PSTATE_ID)
    );
    println!(
        "PS_SHADERDISKCACHE_MAX_SIZE (0x{:08X}) = {:?}",
        NV_PS_SHADERDISKCACHE_MAX_SIZE_ID,
        os.nv_drs_get(NV_PS_SHADERDISKCACHE_MAX_SIZE_ID)
    );

    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("inspect example is Windows-only");
}
