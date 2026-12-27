//! Sonda de la fase 2. Solo lee: no toca la pantalla. `sonda [bundle]`
use std::time::{Duration, Instant};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t = Instant::now();
    let d = ictl_device::Device::find(None).await?;
    println!("iOS {} · desarrollador {} · {:?}", d.info().await?.product_version, d.developer_mode_enabled().await?, t.elapsed());
    println!("{} apps · {:?}", d.list_apps(false).await?.len(), t.elapsed());
    let mut n = d.open_tunnel().await?;
    println!("túnel · {:?} · accesibilidad {} · imagen {}", t.elapsed(), n.ax_supported(), n.ddi_mounted().await?.is_some());
    if let Some(b) = std::env::args().nth(1) {
        n.launch_foreground(&b, None).await?;
        tokio::time::sleep(Duration::from_millis(1200)).await;
    }
    println!("pantallas {:?}", n.list_displays().await?);
    let t = Instant::now();
    let p = n.ax_screen(Duration::from_secs(8), true).await?;
    println!("leída en {:?} · {} elementos · completa {} · inicio {} · encima {}", t.elapsed(), p.app.len(), p.app_complete, p.springboard_front, p.overlays.len());
    for e in p.app.iter().filter(|e| !e.label.is_empty() || !e.value.is_empty()).take(45) {
        println!("{:?} t{} v{} r{} {:x} | {} | {}", e.frame.map(|f| (f.0 as i32, f.1 as i32, f.2 as i32, f.3 as i32)), e.xc_type, e.visible as u8, e.remote as u8, e.traits, e.label, e.value);
    }
    for e in &p.overlays { println!("encima {:?} {:x} {}", e.frame, e.traits, e.label.chars().take(12).collect::<String>()); }
    n.close().await;
    Ok(())
}
