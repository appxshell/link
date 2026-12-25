//! A host's identity and roster, as a program that embeds link-core meets them.
//!
//! Nothing pairs yet, so a test that needs a device on the roster starts from a roster file in the documented format.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use link_core::{ChangeError, Host, KeyStore, OpenError, Platform, iroh::SecretKey};
use tempfile::TempDir;

/// A state folder that doesn't exist yet, in a folder that goes away with the test.
fn state_folder() -> (TempDir, PathBuf) {
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("link");
    (parent, folder)
}

/// Writes `text` as the roster of a host that has already run in `folder`.
fn write_roster(folder: &Path, text: &str) {
    drop(Host::open(folder, KeyStore::File).unwrap());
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

#[test]
fn a_host_is_the_same_device_after_a_restart() {
    let (_parent, folder) = state_folder();

    let first = Host::open(&folder, KeyStore::File).unwrap().id();
    let second = Host::open(&folder, KeyStore::File).unwrap().id();

    assert_eq!(first, second);
}

#[test]
fn a_host_in_another_folder_is_another_device() {
    let (_parent, folder) = state_folder();
    let (_other_parent, other_folder) = state_folder();

    let one = Host::open(&folder, KeyStore::File).unwrap();
    let other = Host::open(&other_folder, KeyStore::File).unwrap();

    assert_ne!(one.id(), other.id());
}

#[test]
fn a_supplied_key_is_the_identity_and_is_not_kept() {
    let (_parent, folder) = state_folder();
    let key = SecretKey::generate();

    let host = Host::open(&folder, KeyStore::Supplied(key.clone())).unwrap();

    assert_eq!(host.id(), key.public());
    assert!(!folder.join("identity.key").exists());
}

#[test]
fn the_key_file_reads_as_a_key_to_supply() {
    let (_parent, folder) = state_folder();
    let id = Host::open(&folder, KeyStore::File).unwrap().id();

    let text = fs::read_to_string(folder.join("identity.key")).unwrap();
    let key: SecretKey = text.trim_end().parse().unwrap();

    assert_eq!(key.public(), id);
}

#[test]
fn the_roster_is_read_as_documented() {
    let (_parent, folder) = state_folder();
    let (phone, laptop, text) = two_devices();
    write_roster(&folder, &text);

    let host = Host::open(&folder, KeyStore::File).unwrap();

    let [first, second] = host.devices() else {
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

#[test]
fn a_new_name_is_there_after_a_restart() {
    let (_parent, folder) = state_folder();
    let (phone, _, text) = two_devices();
    write_roster(&folder, &text);

    let mut host = Host::open(&folder, KeyStore::File).unwrap();
    host.rename(phone.public(), "  Old phone ").unwrap();
    drop(host);

    let host = Host::open(&folder, KeyStore::File).unwrap();
    assert_eq!(host.devices()[0].name, "Old phone");
    assert_eq!(host.devices()[1].name, "Laptop");
}

#[test]
fn a_name_that_cannot_be_shown_is_refused() {
    let (_parent, folder) = state_folder();
    let (phone, _, text) = two_devices();
    write_roster(&folder, &text);
    let mut host = Host::open(&folder, KeyStore::File).unwrap();

    for name in ["", "   ", "two\nlines", "\u{1b}[2Jcleared", &"x".repeat(65)] {
        let refused = host.rename(phone.public(), name);
        assert!(matches!(refused, Err(ChangeError::InvalidName)), "{name:?}");
    }

    assert_eq!(host.devices()[0].name, "Aning's phone");
}

#[test]
fn a_revoked_device_stays_gone_after_a_restart() {
    let (_parent, folder) = state_folder();
    let (phone, laptop, text) = two_devices();
    write_roster(&folder, &text);

    let mut host = Host::open(&folder, KeyStore::File).unwrap();
    let revoked = host.revoke(phone.public()).unwrap();
    assert_eq!(revoked.name, "Aning's phone");
    assert!(matches!(
        host.revoke(phone.public()),
        Err(ChangeError::UnknownDevice(id)) if id == phone.public()
    ));
    drop(host);

    let host = Host::open(&folder, KeyStore::File).unwrap();
    let left: Vec<_> = host.devices().iter().map(|device| device.id).collect();
    assert_eq!(left, [laptop.public()]);
}

#[test]
fn a_folder_has_one_host_at_a_time() {
    let (_parent, folder) = state_folder();
    let running = Host::open(&folder, KeyStore::File).unwrap();

    let second = Host::open(&folder, KeyStore::File);
    assert!(matches!(second, Err(OpenError::InUse(_))));

    drop(running);
    Host::open(&folder, KeyStore::File).unwrap();
}

#[test]
fn a_damaged_file_is_refused_and_left_alone() {
    let (_parent, folder) = state_folder();
    let (_, _, text) = two_devices();
    let cut_short = &text[..text.len() / 2];
    write_roster(&folder, cut_short);

    let refused = Host::open(&folder, KeyStore::File);
    assert!(matches!(refused, Err(OpenError::RosterDamaged { .. })));
    let after = fs::read_to_string(folder.join("roster.json")).unwrap();
    assert_eq!(after, cut_short);

    fs::remove_file(folder.join("roster.json")).unwrap();
    fs::write(folder.join("identity.key"), "").unwrap();

    let refused = Host::open(&folder, KeyStore::File);
    assert!(matches!(refused, Err(OpenError::KeyDamaged(_))));
    assert_eq!(fs::read(folder.join("identity.key")).unwrap(), b"");
}

#[test]
fn a_roster_from_a_newer_link_is_refused() {
    let (_parent, folder) = state_folder();
    write_roster(&folder, r#"{ "version": 2, "people": {} }"#);

    let refused = Host::open(&folder, KeyStore::File);

    assert!(matches!(
        refused,
        Err(OpenError::RosterNewer { version: 2, .. })
    ));
}

#[cfg(unix)]
#[test]
fn what_a_host_writes_is_closed_to_other_users() {
    use std::os::unix::fs::PermissionsExt;
    let (_parent, folder) = state_folder();
    let (phone, _, text) = two_devices();
    write_roster(&folder, &text);
    let mut host = Host::open(&folder, KeyStore::File).unwrap();
    host.rename(phone.public(), "Phone").unwrap();

    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&folder.join("identity.key")), 0o600);
    assert_eq!(mode(&folder.join("roster.json")), 0o600);
}

#[cfg(unix)]
#[test]
fn a_key_that_others_can_read_stops_the_host() {
    let (_parent, folder) = state_folder();
    drop(Host::open(&folder, KeyStore::File).unwrap());
    let key = folder.join("identity.key");
    set_mode(&key, 0o644);

    let error = Host::open(&folder, KeyStore::File).unwrap_err();

    assert_eq!(
        error.to_string(),
        format!(
            "The key file can be read by other users. Set its mode to 600: {}",
            key.display()
        )
    );
}

#[cfg(unix)]
#[test]
fn a_folder_or_roster_that_others_can_open_stops_the_host() {
    let (_parent, folder) = state_folder();
    let (_, _, text) = two_devices();
    write_roster(&folder, &text);

    set_mode(&folder.join("roster.json"), 0o664);
    let refused = Host::open(&folder, KeyStore::File);
    assert!(matches!(refused, Err(OpenError::RosterShared(_))));

    set_mode(&folder, 0o755);
    let refused = Host::open(&folder, KeyStore::File);
    assert!(matches!(refused, Err(OpenError::FolderShared(_))));
}
