//! Checks a manifest the way the app does and downloads this platform's package:
//! `cargo run -p fullpedal-update --example check [manifest-url] [installed-version]`

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let url = args
        .next()
        .unwrap_or_else(|| fullpedal_update::MANIFEST_URL.into());
    let current = args.next().unwrap_or_else(|| "0.0.0".into()).parse()?;
    let Some(manifest) = fullpedal_update::check(&url, &current)? else {
        println!("{current} is up to date");
        return Ok(());
    };
    println!("{} is available", manifest.version);
    for release in manifest.changes_since(&current) {
        println!("\n{} ({})", release.version, release.date);
        for section in &release.sections {
            println!("  {}", section.kind);
            for item in &section.items {
                println!("    - {item}");
            }
        }
    }
    let platform = fullpedal_update::platform();
    let Some(asset) = manifest.asset(platform) else {
        println!("\nno package for {platform}");
        return Ok(());
    };
    let dir = std::env::temp_dir().join("fullpedal-update-check");
    let path = fullpedal_update::download(asset, &dir, |_, _| {})?;
    println!("\ndownloaded and verified {}", path.display());
    Ok(())
}
