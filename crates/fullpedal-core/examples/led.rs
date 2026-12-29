//! Sets the pedal's LED: `cargo run --example led -- ff7955`.

use fullpedal_core::config::Color;
use fullpedal_core::device::Device;

fn main() -> anyhow::Result<()> {
    let hex = std::env::args().nth(1).unwrap_or_else(|| "ff7955".into());
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16)?;
    let [_, r, g, b] = value.to_be_bytes();
    Device::open()?.set_led(Color::rgb(r, g, b))?;
    Ok(())
}
