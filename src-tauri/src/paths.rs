//! Where Resik keeps settings, logs and data on each OS (design 6.8).
//! Paths are built as text with the target OS separator so every OS rule
//! can be tested on any host.

use std::path::PathBuf;

pub const APP_ID: &str = "io.github.fahroediin.resik";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Mac,
    Linux,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Linux
        }
    }

    pub fn separator(self) -> char {
        match self {
            Self::Windows => '\\',
            _ => '/',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingEnv(pub &'static str);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    sep: char,
}

fn join(sep: char, base: &str, parts: &[&str]) -> PathBuf {
    let mut text = base.trim_end_matches(['/', '\\']).to_string();
    for part in parts {
        text.push(sep);
        text.push_str(part);
    }
    PathBuf::from(text)
}

impl AppPaths {
    pub fn from_env() -> Result<Self, MissingEnv> {
        Self::resolve(Os::current(), &|key: &str| std::env::var(key).ok())
    }

    pub fn resolve(os: Os, env: &dyn Fn(&str) -> Option<String>) -> Result<Self, MissingEnv> {
        let get = |key: &'static str| env(key).filter(|v| !v.is_empty()).ok_or(MissingEnv(key));
        let sep = os.separator();
        let (config_dir, data_dir) = match os {
            Os::Windows => (
                join(sep, &get("APPDATA")?, &["Resik"]),
                join(sep, &get("LOCALAPPDATA")?, &["Resik"]),
            ),
            Os::Mac => {
                let dir = join(sep, &get("HOME")?, &["Library", "Application Support", APP_ID]);
                (dir.clone(), dir)
            }
            Os::Linux => {
                let home = get("HOME")?;
                let xdg = |key: &str, fallback: &[&str]| match env(key) {
                    Some(v) if v.starts_with('/') => join(sep, &v, &["resik"]),
                    _ => {
                        let mut parts = fallback.to_vec();
                        parts.push("resik");
                        join(sep, &home, &parts)
                    }
                };
                (
                    xdg("XDG_CONFIG_HOME", &[".config"]),
                    xdg("XDG_DATA_HOME", &[".local", "share"]),
                )
            }
        };
        Ok(Self { config_dir, data_dir, sep })
    }

    fn under(&self, base: &std::path::Path, name: &str) -> PathBuf {
        join(self.sep, &base.to_string_lossy(), &[name])
    }

    pub fn settings_file(&self) -> PathBuf {
        self.under(&self.config_dir, "settings.json")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.under(&self.data_dir, "logs")
    }

    pub fn last_scan_file(&self) -> PathBuf {
        self.under(&self.data_dir, "last-scan.json")
    }

    pub fn last_measure_file(&self) -> PathBuf {
        self.under(&self.data_dir, "last-measure.json")
    }

    pub fn ipc_dir(&self) -> PathBuf {
        self.under(&self.data_dir, "ipc")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> =
            pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k: &str| map.get(k).cloned()
    }

    fn s(p: &std::path::Path) -> String {
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn windows_uses_appdata_and_localappdata() {
        let e = env(&[
            ("APPDATA", r"C:\Users\budi\AppData\Roaming"),
            ("LOCALAPPDATA", r"C:\Users\budi\AppData\Local"),
        ]);
        let p = AppPaths::resolve(Os::Windows, &e).unwrap();
        assert_eq!(s(&p.config_dir), r"C:\Users\budi\AppData\Roaming\Resik");
        assert_eq!(s(&p.data_dir), r"C:\Users\budi\AppData\Local\Resik");
        assert_eq!(s(&p.settings_file()), r"C:\Users\budi\AppData\Roaming\Resik\settings.json");
        assert_eq!(s(&p.logs_dir()), r"C:\Users\budi\AppData\Local\Resik\logs");
        assert_eq!(s(&p.ipc_dir()), r"C:\Users\budi\AppData\Local\Resik\ipc");
    }

    #[test]
    fn macos_uses_application_support() {
        let e = env(&[("HOME", "/Users/budi")]);
        let p = AppPaths::resolve(Os::Mac, &e).unwrap();
        let base = "/Users/budi/Library/Application Support/io.github.fahroediin.resik";
        assert_eq!(s(&p.config_dir), base);
        assert_eq!(s(&p.data_dir), base);
        assert_eq!(s(&p.settings_file()), format!("{base}/settings.json"));
    }

    #[test]
    fn linux_follows_xdg_defaults() {
        let e = env(&[("HOME", "/home/budi")]);
        let p = AppPaths::resolve(Os::Linux, &e).unwrap();
        assert_eq!(s(&p.config_dir), "/home/budi/.config/resik");
        assert_eq!(s(&p.data_dir), "/home/budi/.local/share/resik");
        assert_eq!(s(&p.logs_dir()), "/home/budi/.local/share/resik/logs");
    }

    #[test]
    fn linux_honours_absolute_xdg_and_ignores_relative() {
        let e = env(&[
            ("HOME", "/home/budi"),
            ("XDG_CONFIG_HOME", "/home/budi/cfg"),
            ("XDG_DATA_HOME", "relative/data"),
        ]);
        let p = AppPaths::resolve(Os::Linux, &e).unwrap();
        assert_eq!(s(&p.config_dir), "/home/budi/cfg/resik");
        assert_eq!(s(&p.data_dir), "/home/budi/.local/share/resik");
    }

    #[test]
    fn missing_environment_is_an_error() {
        assert!(AppPaths::resolve(Os::Windows, &env(&[])).is_err());
        assert!(AppPaths::resolve(Os::Linux, &env(&[])).is_err());
    }
}
