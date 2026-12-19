//! Notifications from window-less jobs, through the OS and without a web view.

use crate::settings::Lang;
use crate::virus::Report;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub body: String,
    /// Shown even when the user switched notifications off.
    pub urgent: bool,
}

fn message(lang: Lang, id: (&str, &str), en: (&str, &str)) -> Message {
    let (title, body) = if lang == Lang::Id { id } else { en };
    Message { title: title.into(), body: body.into(), urgent: false }
}

/// Same style as the window: one decimal from GB upward.
fn size(bytes: u64, lang: Lang) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut value, mut unit) = (bytes as f64, 0);
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let text = if unit >= 3 { format!("{value:.1}") } else { format!("{value:.0}") };
    format!("{} {}", if lang == Lang::Id { text.replace('.', ",") } else { text }, UNITS[unit])
}

/// `freed` is None when the clean-up failed.
pub fn cleaned(freed: Option<u64>, lang: Lang) -> Message {
    match freed {
        None => message(
            lang,
            ("Bersih otomatis gagal", "Buka Pembersih di Resik untuk mencoba lagi."),
            ("Automatic clean-up failed", "Open Cleaner in Resik to try again."),
        ),
        Some(0) => message(
            lang,
            ("Bersih otomatis selesai", "Tidak ada yang perlu dibersihkan."),
            ("Automatic clean-up finished", "There was nothing to clean."),
        ),
        Some(bytes) => {
            let amount = size(bytes, lang);
            message(
                lang,
                ("Bersih otomatis selesai", &format!("{amount} dibebaskan.")),
                ("Automatic clean-up finished", &format!("{amount} freed.")),
            )
        }
    }
}

pub fn scanned(outcome: &Result<Report, String>, lang: Lang) -> Message {
    match outcome {
        Err(_) => message(
            lang,
            ("Pindai otomatis gagal", "Buka Pindai Virus di Resik untuk mencoba lagi."),
            ("Automatic scan failed", "Open Virus Scan in Resik to try again."),
        ),
        Ok(report) if report.threats.is_empty() => message(
            lang,
            ("Pindai otomatis selesai", "Tidak ada ancaman yang ditemukan."),
            ("Automatic scan finished", "No threats were found."),
        ),
        Ok(report) => {
            let (count, first) = (report.threats.len(), &report.threats[0].name);
            let threats = if count == 1 { "1 threat found".into() } else { format!("{count} threats found") };
            let found = message(
                lang,
                (&format!("{count} ancaman ditemukan"), &format!("{first}. Lihat Pindai Virus di Resik.")),
                (&threats, &format!("{first}. See Virus Scan in Resik.")),
            );
            Message { urgent: true, ..found }
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::Message;
    use crate::paths::APP_ID;
    use crate::schedule::xml;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::HSTRING;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    fn key() -> String {
        format!(r"Software\Classes\AppUserModelId\{APP_ID}")
    }

    /// A click on a found threat opens the list in Windows Security.
    pub fn toast(message: &Message) -> String {
        let click = if message.urgent { r#" activationType="protocol" launch="windowsdefender://threat""# } else { "" };
        format!(
            r#"<toast{click}><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
            xml(&message.title),
            xml(&message.body)
        )
    }

    pub fn show(message: &Message) -> Result<(), String> {
        // Windows drops toasts from an app it does not know by name.
        let (known, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(key()).map_err(|e| e.to_string())?;
        known.set_value("DisplayName", &"Resik").map_err(|e| e.to_string())?;
        let send = || -> windows::core::Result<()> {
            let document = XmlDocument::new()?;
            document.LoadXml(&HSTRING::from(toast(message)))?;
            let toast = ToastNotification::CreateToastNotification(&document)?;
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
        };
        send().map_err(|e| e.to_string())?;
        // The process ends right after this; give Windows time to take the message.
        std::thread::sleep(std::time::Duration::from_millis(300));
        Ok(())
    }

    pub fn forget() {
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey(key());
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Message;
    use crate::platform::applescript_string;
    use std::path::Path;

    pub fn show(message: &Message) -> Result<(), String> {
        let (title, body) = (applescript_string(&message.title), applescript_string(&message.body));
        let script = format!("display notification {body} with title \"Resik\" subtitle {title}");
        let status = crate::tools::quiet(Path::new("/usr/bin/osascript")).arg("-e").arg(script).status();
        match status {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(status.to_string()),
            Err(e) => Err(e.to_string()),
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::Message;
    use gio::glib::Variant;
    use gio::prelude::*;
    use std::collections::HashMap;

    pub fn show(message: &Message) -> Result<(), String> {
        const NAME: &str = "org.freedesktop.Notifications";
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(|e| e.to_string())?;
        let hints = HashMap::from([("urgency".to_string(), (if message.urgent { 2u8 } else { 1u8 }).to_variant())]);
        let actions: Vec<String> = vec![];
        let call: Variant =
            ("Resik", 0u32, "resik", message.title.as_str(), message.body.as_str(), actions, hints, -1i32).to_variant();
        bus.call_sync(
            Some(NAME),
            "/org/freedesktop/Notifications",
            NAME,
            "Notify",
            Some(&call),
            None,
            gio::DBusCallFlags::NONE,
            5000,
            gio::Cancellable::NONE,
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

pub fn show(message: &Message) -> Result<(), String> {
    imp::show(message)
}

/// Undo what showing a notification left in the system.
pub fn forget() {
    #[cfg(windows)]
    imp::forget();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virus::{Severity, State, Threat};

    fn report(count: usize) -> Result<Report, String> {
        let threat = Threat {
            name: "Virus:DOS/EICAR_Test_File".into(),
            severity: Severity::Severe,
            state: State::Open,
            time: None,
            path: String::new(),
        };
        Ok(Report { files: None, unreadable: 0, threats: vec![threat; count] })
    }

    #[test]
    fn only_found_threats_are_urgent() {
        for lang in [Lang::Id, Lang::En] {
            assert!(scanned(&report(1), lang).urgent);
            assert!(!scanned(&report(0), lang).urgent && !scanned(&Err("x".into()), lang).urgent);
            assert!(!cleaned(Some(1), lang).urgent && !cleaned(None, lang).urgent);
        }
    }

    #[test]
    fn texts_are_short_and_in_the_chosen_language() {
        assert_eq!(cleaned(Some(1_288_490_189), Lang::Id).body, "1,2 GB dibebaskan.");
        assert_eq!(cleaned(Some(1_288_490_189), Lang::En).body, "1.2 GB freed.");
        assert_eq!(cleaned(Some(5 << 20), Lang::Id).body, "5 MB dibebaskan.");
        assert_eq!(cleaned(Some(0), Lang::Id).body, "Tidak ada yang perlu dibersihkan.");
        assert_eq!(scanned(&report(1), Lang::En).title, "1 threat found");
        assert_eq!(scanned(&report(3), Lang::Id).title, "3 ancaman ditemukan");
        assert!(scanned(&report(3), Lang::Id).body.starts_with("Virus:DOS/EICAR_Test_File. "));
    }

    #[cfg(windows)]
    #[test]
    fn toast_text_is_valid_xml_whatever_the_name_is() {
        let message = Message { title: "a < b & \"c\"".into(), body: "</text><script>".into(), urgent: true };
        let text = imp::toast(&message);
        assert!(text.contains("a &lt; b &amp; &quot;c&quot;") && !text.contains("<script>"), "{text}");
        let document = windows::Data::Xml::Dom::XmlDocument::new().unwrap();
        document.LoadXml(&windows::core::HSTRING::from(text)).unwrap();
    }
}
