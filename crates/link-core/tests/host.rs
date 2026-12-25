//! A host's identity and roster, as a program that embeds link-core meets them.
//!
//! Where a test needs devices on the roster, it starts from a roster file in the documented format.

mod support;

use std::{
    fs,
    path::Path,
    time::{Duration, UNIX_EPOCH},
};

use link_core::{
    ChangeError, Host, KeyStore, Platform, StartError,
    iroh::{EndpointId, SecretKey},
};
use support::{host_config, state_folder};

/// Starts the host that lives in `folder`.
async fn start(folder: &Path) -> Result<Host, StartError> {
    Host::start(host_config(folder)).await
}

/// Stops a host and lets go of its folder.
async fn end(host: Host) {
    host.stop().await;
}

/// The identity of the host that lives in `folder`, which doesn't run any more when this returns.
async fn id_in(folder: &Path) -> EndpointId {
    let host = start(folder).await.unwrap();
    let id = host.id();
    end(host).await;
    id
}

/// Writes `text` as the roster of a host that has already run in `folder`.
async fn write_roster(folder: &Path, text: &str) {
    id_in(folder).await;
    let path = folder.join("roster.json");
    fs::write(&path, text).unwrap();
    set_mode(&path, 0o600);
}

fn two_devices() -> (SecretKey, SecretKey, String) {
    let (phone, laptop) = (SecretKey::generate(), SecretKey::generate());
    let text = format!(
        r#"{{
  "version": 1,
  "devices": [
    {{ "id": "{}", "name": "Aning's phone", "platform": "ios", "joined": 1798000000, "last_online": 1798003600 }},
    {{ "id": "{}", "name": "Laptop", "platform": "macos", "joined": 1798000100, "last_online": null }}
  ]
}}"#,
        phone.public(),
        laptop.public()
    );
    (phone, laptop, text)
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(not(unix))]
fn set_mode(_: &Path, _: u32) {}

#[tokio::test]
async fn a_host_is_the_same_device_after_a_restart() {
    let (_parent, folder) = state_folder();

    let first = id_in(&folder).await;
    let second = id_in(&folder).await;

    assert_eq!(first, second);
}

#[tokio::test]
async fn a_host_in_another_folder_is_another_device() {
    let (_parent, folder) = state_folder();
    let (_other_parent, other_folder) = state_folder();

    let one = start(&folder).await.unwrap();
    let other = start(&other_folder).await.unwrap();

    assert_ne!(one.id(), other.id());
}

#[tokio::test]
async fn a_supplied_key_is_the_identity_and_is_not_kept() {
    let (_parent, folder) = state_folder();
    let key = SecretKey::generate();

    let host = {
        let mut config = host_config(&folder);
        config.key_store = KeyStore::Supplied(key.clone());
        Host::start(config).await.unwrap()
    };

    assert_eq!(host.id(), key.public());
    assert!(!folder.join("identity.key").exists());
}

#[tokio::test]
async fn the_key_file_reads_as_a_key_to_supply() {
    let (_parent, folder) = state_folder();
    let id = id_in(&folder).await;

    let text = fs::read_to_string(folder.join("identity.key")).unwrap();
    let key: SecretKey = text.trim_end().parse().unwrap();

    assert_eq!(key.public(), id);
}

#[tokio::test]
async fn the_roster_is_read_as_documented() {
    let (_parent, folder) = state_folder();
    let (phone, laptop, text) = two_devices();
    write_roster(&folder, &text).await;

    let host = start(&folder).await.unwrap();

    let [first, second] = &host.devices()[..] else {
        panic!("two devices, not {:?}", host.devices());
    };
    assert_eq!(first.id, phone.public());
    assert_eq!(first.name, "Aning's phone");
    assert_eq!(first.platform, Platform::Ios);
    assert_eq!(
        first.joined,
        UNIX_EPOCH + Duration::from_secs(1_798_000_000)
    );
    assert_eq!(
        first.last_online,
        Some(UNIX_EPOCH + Duration::from_secs(1_798_003_600))
    );
    assert_eq!(second.id, laptop.public());
    assert_eq!(second.last_online, None);
}

#[tokio::test]
async fn a_new_name_is_there_after_a_restart() {
    let (_parent, folder) = state_folder();
    let (phone, _, text) = two_devices();
    write_roster(&folder, &text).await;

    let host = start(&folder).await.unwrap();
    host.rename(phone.public(), "  Old phone ").await.unwrap();
    end(host).await;

    let host = start(&folder).await.unwrap();
    assert_eq!(host.devices()[0].name, "Old phone");
    assert_eq!(host.devices()[1].name, "Laptop");
}

#[tokio::test]
async fn a_name_that_cannot_be_shown_is_refused() {
    let (_parent, folder) = state_folder();
    let (phone, _, text) = two_devices();
    write_roster(&folder, &text).await;
    let host = start(&folder).await.unwrap();

    for name in ["", "   ", "two\nlines", "\u{1b}[2Jcleared", &"x".repeat(65)] {
        let refused = host.rename(phone.public(), name).await;
        assert!(matches!(refused, Err(ChangeError::InvalidName)), "{name:?}");
    }

    assert_eq!(host.devices()[0].name, "Aning's phone");
}

#[tokio::test]
async fn a_revoked_device_stays_gone_after_a_restart() {
    let (_parent, folder) = state_folder();
    let (phone, laptop, text) = two_devices();
    write_roster(&folder, &text).await;

    let host = start(&folder).await.unwrap();
    let revoked = host.revoke(phone.public()).await.unwrap();
    assert_eq!(revoked.name, "Aning's phone");
    assert!(matches!(
        host.revoke(phone.public()).await,
        Err(ChangeError::UnknownDevice(id)) if id == phone.public()
    ));
    end(host).await;

    let host = start(&folder).await.unwrap();
    let left: Vec<_> = host.devices().iter().map(|device| device.id).collect();
    assert_eq!(left, [laptop.public()]);
}

#[tokio::test]
async fn a_folder_has_one_host_at_a_time() {
    let (_parent, folder) = state_folder();
    let running = start(&folder).await.unwrap();

    let second = start(&folder).await;
    assert!(matches!(second, Err(StartError::InUse(_))));

    end(running).await;
    start(&folder).await.unwrap();
}

#[tokio::test]
async fn a_damaged_file_is_refused_and_left_alone() {
    let (_parent, folder) = state_folder();
    let (_, _, text) = two_devices();
    let cut_short = &text[..text.len() / 2];
    write_roster(&folder, cut_short).await;

    let refused = start(&folder).await;
    assert!(matches!(refused, Err(StartError::FileDamaged { .. })));
    let after = fs::read_to_string(folder.join("roster.json")).unwrap();
    assert_eq!(after, cut_short);

    fs::remove_file(folder.join("roster.json")).unwrap();
    fs::write(folder.join("identity.key"), "").unwrap();

    let refused = start(&folder).await;
    assert!(matches!(refused, Err(StartError::KeyDamaged(_))));
    assert_eq!(fs::read(folder.join("identity.key")).unwrap(), b"");
}

#[tokio::test]
async fn a_roster_from_a_newer_link_is_refused() {
    let (_parent, folder) = state_folder();
    write_roster(&folder, r#"{ "version": 2, "people": {} }"#).await;

    let refused = start(&folder).await;

    assert!(matches!(
        refused,
        Err(StartError::FileNewer { version: 2, .. })
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn what_a_host_writes_is_closed_to_other_users() {
    use std::os::unix::fs::PermissionsExt;
    let (_parent, folder) = state_folder();
    let (phone, _, text) = two_devices();
    write_roster(&folder, &text).await;
    let host = start(&folder).await.unwrap();
    host.rename(phone.public(), "Phone").await.unwrap();

    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&folder.join("identity.key")), 0o600);
    assert_eq!(mode(&folder.join("roster.json")), 0o600);
}

#[cfg(unix)]
#[tokio::test]
async fn a_key_that_others_can_read_stops_the_host() {
    let (_parent, folder) = state_folder();
    id_in(&folder).await;
    let key = folder.join("identity.key");
    set_mode(&key, 0o644);

    let error = start(&folder).await.unwrap_err();

    assert_eq!(
        error.to_string(),
        format!(
            "The file can be opened by other users. Set its mode to 600: {}",
            key.display()
        )
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_folder_or_roster_that_others_can_open_stops_the_host() {
    let (_parent, folder) = state_folder();
    let (_, _, text) = two_devices();
    write_roster(&folder, &text).await;

    set_mode(&folder.join("roster.json"), 0o664);
    let refused = start(&folder).await;
    assert!(matches!(refused, Err(StartError::FileShared(_))));

    set_mode(&folder, 0o755);
    let refused = start(&folder).await;
    assert!(matches!(refused, Err(StartError::FolderShared(_))));
}

#[tokio::test]
async fn a_host_with_settings_that_cannot_work_doesnt_start() {
    let (_parent, folder) = state_folder();

    let mut config = host_config(&folder);
    config.name = "two\nlines".to_owned();
    let refused = Host::start(config).await;
    assert!(matches!(refused, Err(StartError::InvalidName)));

    for page in [
        "http://app.example/pair",
        "https://app.example/pair#here",
        "myapp://pair",
        "app.example/pair",
    ] {
        let mut config = host_config(&folder);
        config.pairing_page = Some(page.to_owned());
        let refused = Host::start(config).await;
        assert!(
            matches!(&refused, Err(StartError::InvalidPairingPage(named)) if named == page),
            "{page}: {refused:?}"
        );
    }

    let mut config = host_config(&folder);
    config.alpns.push(b"xshell/link/pair/2".to_vec());
    let refused = Host::start(config).await;
    assert!(matches!(refused, Err(StartError::ReservedAlpn(name)) if name == "xshell/link/pair/2"));
    assert!(!folder.exists(), "nothing was made for them");
}
