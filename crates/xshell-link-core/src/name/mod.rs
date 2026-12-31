//! The name people see a device or a host by.

/// The longest name, in characters. Names come from other devices, so they have a limit.
pub(crate) const MAX: usize = 64;

/// `name` without the spaces around it, or `None` when it can't be shown: it is empty, too long, or has a control
/// character. Names reach terminals and logs, so nothing in one may act there.
pub(crate) fn showable(name: &str) -> Option<String> {
    let name = name.trim();
    let length = name.chars().count();
    let fits = (1..=MAX).contains(&length) && !name.chars().any(char::is_control);
    fits.then(|| name.to_owned())
}
