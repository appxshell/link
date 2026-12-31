//! An invitation in the terminal: a QR code to scan, the same link to copy, and a short code to type when asked for.

use std::{
    fmt::Write,
    sync::Arc,
    time::{Duration, SystemTime},
};

use qrcode::{Color, EcLevel, QrCode, types::QrError};
use xshell_link_sdk::{Host, Invitation};

/// How long a link lets a device in: time to fetch the phone, and little for anyone else who sees it.
const LIFETIME: Duration = Duration::from_secs(5 * 60);

/// The light border that a reader needs around the code, in modules.
const BORDER: usize = 4;

/// Shows a new invitation and waits for what becomes of it.
pub(crate) async fn offer(host: Arc<Host>, with_code: bool) {
    let invitation = if with_code {
        invite_with_code(&host).await
    } else {
        host.invite(LIFETIME).await
    };
    let link = invitation.link();
    let minutes = LIFETIME.as_secs() / 60;
    println!("\nTo pair a device, scan this with its camera or paste the link in the app.");
    println!("It lets one device in, within {minutes} minutes.\n");
    // A link too long for a code can still be pasted.
    if let Ok(code) = qr_code(link) {
        println!("{code}");
    }
    println!("{link}\n");
    if let Some(code) = invitation.code() {
        println!("Or type this code in the app: {code}\n");
    }
    if invitation.local_only() {
        println!("No relay is connected, so only a device on the same network can use it.\n");
    }
    // Let go of the host while waiting: its stopping ends the wait.
    drop(host);
    if invitation.code_voided().await {
        println!(
            "The code was tried too often and no longer works. The link still does. Press Enter for a new one."
        );
    }
    match invitation.paired().await {
        Some(device) => println!("{} has paired", device.name),
        None if SystemTime::now() < invitation.expires() => {} // The host is stopping.
        None => println!(
            "The link has expired. Press Enter for a new one, or start again with --invite."
        ),
    }
}

/// An invitation with a short code, or one without when there can be none now.
async fn invite_with_code(host: &Host) -> Invitation {
    match host.invite_with_code(LIFETIME).await {
        Ok(invitation) => invitation,
        Err(error) => {
            println!("There is no short code: {error}.");
            host.invite(LIFETIME).await
        }
    }
}

/// The QR code as text, two modules to a character: black on white whatever the terminal's own colors are, since many
/// readers don't know a code with the colors turned round.
fn qr_code(link: &str) -> Result<String, QrError> {
    let code = QrCode::with_error_correction_level(link, EcLevel::L)?;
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
