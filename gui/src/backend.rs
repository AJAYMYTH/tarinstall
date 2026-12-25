//! The GUI never executes archive contents or invokes sudo directly.
//! Read-only commands use pipes. Mutating commands use Konsole and the CLI's
//! existing interactive confirmation and privilege boundary.
use std::{ffi::OsString, path::{Path, PathBuf}, process::Command};

pub const CLI: &str = "/usr/local/bin/tarinstall";
pub const KONSOLE: &str = "/usr/bin/konsole";
pub const KDIALOG: &str = "/usr/bin/kdialog";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub revision: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Install, Update, Reinstall }

impl Mode {
    pub fn verb(self) -> &'static str {
        match self { Self::Install => "install", Self::Update => "update", Self::Reinstall => "reinstall" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format { Tar, Zip, AppImage, Rpm }

impl Format {
    pub fn label(self) -> &'static str {
        match self { Self::Tar => "TAR archive", Self::Zip => "ZIP archive", Self::AppImage => "AppImage", Self::Rpm => "Native RPM" }
    }
}

pub fn format(path: &str) -> Option<Format> {
    let p = path.to_ascii_lowercase();
    if p.ends_with(".rpm") { Some(Format::Rpm) }
    else if p.ends_with(".appimage") { Some(Format::AppImage) }
    else if p.ends_with(".zip") { Some(Format::Zip) }
    else if [".tar.gz", ".tar.xz", ".tar.bz2", ".tgz", ".txz", ".tbz2", ".tbz", ".tar"].iter().any(|ext| p.ends_with(*ext)) { Some(Format::Tar) }
    else { None }
}

pub fn valid_id(value: &str) -> bool {
    let b = value.as_bytes();
    !b.is_empty() && b.len() <= 64 && value != "tarinstall"
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || b"._-".contains(x))
}

pub fn valid_rpm(value: &str) -> bool {
    let b = value.as_bytes();
    !b.is_empty() && b.len() <= 200 && b[0].is_ascii_alphanumeric()
        && b.iter().all(|x| x.is_ascii_alphanumeric() || b"+._-".contains(x))
}

pub fn parse_registry(output: &str) -> Vec<Installed> {
    output.lines().filter_map(|line| {
        let mut fields = line.splitn(3, '\t');
        let id = fields.next()?;
        let name = fields.next()?;
        let revision = fields.next()?;
        if !valid_id(id) || name.is_empty() || revision.is_empty() { return None; }
        Some(Installed { id: id.to_owned(), name: name.to_owned(), revision: revision.to_owned() })
    }).collect()
}

#[derive(Clone, Debug)]
pub struct Form {
    pub mode: Mode,
    pub path: String,
    pub id: String,
    pub name: String,
    pub executable: String,
    pub icon: String,
    pub menu: bool,
    pub shortcut: bool,
    pub override_preferences: bool,
}
impl Default for Form {
    fn default() -> Self {
        Self { mode: Mode::Install, path: String::new(), id: String::new(), name: String::new(),
            executable: String::new(), icon: String::new(), menu: true, shortcut: true, override_preferences: false }
    }
}

impl Form {
    pub fn args_for(&self, absolute: &Path, kind: Format) -> Result<Vec<OsString>, String> {
        let id = if self.mode == Mode::Install && kind == Format::Rpm { "" } else { self.id.trim() };
        if self.mode != Mode::Install && id.is_empty() { return Err("Enter the installed application or RPM package ID.".into()); }
        if !id.is_empty() && !(if kind == Format::Rpm { valid_rpm(id) } else { valid_id(id) }) {
            return Err("Invalid application or RPM package ID.".into());
        }
        if kind == Format::Rpm && self.mode == Mode::Reinstall { return Err("Use DNF for native RPM reinstall.".into()); }
        let mut args = vec![OsString::from(self.mode.verb())];
        if self.mode != Mode::Install { args.push(id.into()); }
        args.push(absolute.as_os_str().to_owned());
        if self.mode == Mode::Install && kind != Format::Rpm && !id.is_empty() {
            args.extend([OsString::from("--id"), id.into()]);
        }
        if kind != Format::Rpm {
            for (flag, value) in [("--name", &self.name), ("--exe", &self.executable), ("--icon", &self.icon)] {
                if !value.trim().is_empty() { args.extend([OsString::from(flag), OsString::from(value.trim())]); }
            }
            if self.mode == Mode::Install || self.override_preferences {
                args.push(if self.menu { "--desktop" } else { "--no-desktop" }.into());
            }
        }
        if self.mode == Mode::Install || self.override_preferences {
            args.push(if self.shortcut { "--shortcut" } else { "--no-shortcut" }.into());
        }
        Ok(args)
    }

    pub fn archive(&self) -> Result<(PathBuf, Format), String> {
        let p = self.path.trim();
        let path = std::fs::canonicalize(p).map_err(|e| format!("File not found: {e}"))?;
        if !path.is_file() { return Err("Select a regular application file.".into()); }
        let kind = format(&path.to_string_lossy()).ok_or_else(|| "Unsupported file extension.".to_owned())?;
        Ok((path, kind))
    }

    pub fn arguments(&self) -> Result<Vec<OsString>, String> {
        let (p, kind) = self.archive()?;
        self.args_for(&p, kind)
    }
}

pub fn read(args: &[OsString]) -> Result<String, String> {
    let out = Command::new(CLI).args(args).output().map_err(|e| format!("Could not start tarinstall: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let result = if stderr.trim().is_empty() { stdout.into_owned() } else { format!("{stdout}\n{stderr}") };
    if out.status.success() { Ok(result) } else { Err(format!("CLI returned {}\n{}", out.status, result)) }
}

pub fn terminal(args: &[OsString]) -> Result<(), String> {
    let status = Command::new(KONSOLE)
        .args(["--separate", "--hold", "-e", CLI])
        .args(args)
        .status()
        .map_err(|e| format!("Could not open Konsole: {e}. Install it with DNF."))?;
    if status.success() { Ok(()) } else { Err(format!("Konsole exited with {status}. Check the application status.")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn strings(v: Vec<OsString>) -> Vec<String> { v.into_iter().map(|x| x.into_string().unwrap()).collect() }
    #[test] fn recognized_formats() {
        for ext in ["tar.gz", "tar.xz", "tar.bz2", "tgz", "txz", "tbz2", "tbz", "tar", "zip", "AppImage", "RPM"] {
            assert!(format(&format!("thing.{ext}")).is_some());
        }
        assert_eq!(format("thing.deb"), None);
    }
    #[test] fn validates_identifiers() {
        assert!(valid_id("helium-1"));
        for bad in ["", "-x", "../x", "Hello", "tarinstall", "x;ls"] { assert!(!valid_id(bad)); }
        assert!(valid_rpm("Example+pkg"));
    }
    #[test] fn parses_registry() {
        let apps = parse_registry("No installed applications.\nhelium\tHelium Browser\t20261223T082443.000000Z-test\n");
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "Helium Browser");
    }
    #[test] fn paths_and_names_are_separate_arguments() {
        let f = Form { id: "test".into(), name: "My app; echo hi".into(), ..Form::default() };
        let args = strings(f.args_for(Path::new("/tmp/a package.tar.gz"), Format::Tar).unwrap());
        assert_eq!(args, ["install", "/tmp/a package.tar.gz", "--id", "test", "--name", "My app; echo hi", "--desktop", "--shortcut"]);
    }
    #[test] fn rpm_excludes_portable_options() {
        let f = Form { name: "unused".into(), icon: "unused".into(), ..Form::default() };
        assert_eq!(strings(f.args_for(Path::new("/tmp/example.rpm"), Format::Rpm).unwrap()), ["install", "/tmp/example.rpm", "--shortcut"]);
        let f = Form { mode: Mode::Reinstall, id: "example".into(), ..Form::default() };
        assert!(f.args_for(Path::new("/tmp/example.rpm"), Format::Rpm).is_err());
    }
}
