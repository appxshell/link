//! A pairing code in the terminal: as a QR code to scan, and as text to copy.

use std::{
    fmt::Write,
    sync::Arc,
    time::{Duration, SystemTime},
};

use qrcode::{Color, EcLevel, QrCode, types::QrError};
use xshell_link_rust::Host;

/// How long a code lets a device in: time to fetch the phone, and little for anyone else who sees it.
const LIFETIME: Duration = Duration::from_secs(5 * 60);

/// The light border that a reader needs around the code, in modules.
const BORDER: usize = 4;

/// Shows a new code and waits for what becomes of it.
pub(crate) async fn show(host: Arc<Host>) {
    let code = host.create_code(LIFETIME).await;
    let text = code.text();
    let minutes = LIFETIME.as_secs() / 60;
    println!("\nTo pair a device, scan this in the app on it, or paste the text below there.");
    println!("It lets one device in, within {minutes} minutes.\n");
    // One too long to draw can still be pasted.
    if let Ok(picture) = qr_code(text) {
        println!("{picture}");
    }
    println!("{text}\n");
    if code.local_only() {
        println!("No relay is connected, so only a device on the same network can use it.\n");
    }
    // Let go of the host while waiting: its stopping ends the wait.
    drop(host);
    match code.paired().await {
        Some(device) => println!("{} has paired", device.name),
        None if SystemTime::now() < code.expires() => {} // The host is stopping.
        None => {
            println!("The code has expired. Press Enter for a new one, or start again with --pair.")
        }
    }
}

/// The QR code as text, two modules to a character: black on white whatever the terminal's own colors are, since many
/// readers don't know a code with the colors turned round.
fn qr_code(text: &str) -> Result<String, QrError> {
    let code = QrCode::with_error_correction_level(text, EcLevel::L)?;
    let size = code.width();
    let modules = code.into_colors();
    let dark = |x: usize, y: usize| {
        let inside = |at: usize| at.checked_sub(BORDER).filter(|&at| at < size);
        match (inside(x), inside(y)) {
            (Some(x), Some(y)) => modules[y * size + x] == Color::Dark,
            _ => false,
        }
    };
    let side = size + 2 * BORDER;
    let mut text = String::new();
    for y in (0..side).step_by(2) {
        text.push_str("\x1b[30;107m");
        for x in 0..side {
            text.push(match (dark(x, y), dark(x, y + 1)) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            });
        }
        writeln!(text, "\x1b[0m").expect("writing to a String never fails");
    }
    Ok(text)
}
