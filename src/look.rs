//! The user settings (`~/.config/nirufetch/config.toml`), the distro mark
//! beside the summary, the colour strip and the host and init fields.
//! Everything is a plain file read.

use std::path::Path;

use crate::{logos, read, toml_top_level, Rgb, Style, Sys};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoChoice {
    /// The distribution's mark, Tux for others.
    Distro,
    /// The NIRUX rune.
    Nirux,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoColours {
    /// The active NIRUX theme: accent for the shape, muted for details.
    Theme,
    /// The distribution's own colours.
    Distro,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub logo: LogoChoice,
    pub logo_colours: LogoColours,
    pub palette: bool,
    /// Rows of the default, compact and classic layouts, in order. `None`
    /// keeps the built-in set. `--full` always shows everything.
    pub fields: Option<Vec<String>>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            logo: LogoChoice::Distro,
            logo_colours: LogoColours::Theme,
            palette: true,
            fields: None,
        }
    }
}

/// Every field name `fields` accepts, in the `--full` order.
pub const FIELDS: &[&str] = &[
    "os", "host", "nirux", "kernel", "uptime", "init", "shell", "wm", "terminal", "cpu", "gpu",
    "memory", "swap", "disk", "display", "battery", "packages", "locale", "load", "extras",
    "theme",
];

/// The rows shown without `fields` and without `--full`.
pub const DEFAULT_FIELDS: &[&str] = &[
    "os", "host", "nirux", "kernel", "uptime", "shell", "wm", "terminal", "cpu", "memory", "disk",
    "theme",
];

/// The string items of a TOML array value such as `["os", "cpu"]`, which may
/// span several lines. Only the part before the first table header is read.
fn toml_top_level_array(text: &str, wanted: &str) -> Option<Vec<String>> {
    let mut collecting = false;
    let mut body = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if !collecting {
            if trimmed.starts_with('[') {
                return None;
            }
            let Some((key, value)) = trimmed.split_once('=') else {
                continue;
            };
            if key.trim() != wanted {
                continue;
            }
            let value = value.trim();
            if !value.starts_with('[') {
                return None;
            }
            collecting = true;
            body.push_str(value);
        } else {
            body.push(' ');
            body.push_str(trimmed);
        }
        if collecting {
            // Comments end at the line; strip them outside quotes.
            let mut clean = String::new();
            let mut quoted = false;
            for c in body.chars() {
                match c {
                    '"' => {
                        quoted = !quoted;
                        clean.push(c);
                    }
                    '#' if !quoted => break,
                    _ => clean.push(c),
                }
            }
            body = clean;
            if body.contains(']') {
                let inner = body.trim_start_matches('[').split(']').next()?;
                return Some(
                    inner
                        .split('"')
                        .skip(1)
                        .step_by(2)
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
            }
        }
    }
    None
}

pub fn settings_in(dir: &Path) -> Settings {
    let text = read(dir.join("config.toml"));
    let mut s = Settings::default();
    match toml_top_level(&text, "logo").as_deref() {
        Some("off") | Some("false") | Some("none") => s.logo = LogoChoice::Off,
        Some("nirux") => s.logo = LogoChoice::Nirux,
        _ => {}
    }
    if toml_top_level(&text, "logo_colors").as_deref() == Some("distro") {
        s.logo_colours = LogoColours::Distro;
    }
    if toml_top_level(&text, "palette").as_deref() == Some("false") {
        s.palette = false;
    }
    s.fields = toml_top_level_array(&text, "fields").map(|list| {
        let mut seen = Vec::new();
        for name in list {
            if FIELDS.contains(&name.as_str()) && !seen.contains(&name) {
                seen.push(name);
            }
        }
        seen
    });
    s
}

/// `ID` and `ID_LIKE` from os-release.
fn distro_ids(sys: &Sys) -> Vec<String> {
    let mut text = sys.read("/etc/os-release");
    if text.is_empty() {
        text = sys.read("/usr/lib/os-release");
    }
    let mut ids = Vec::new();
    for key in ["ID=", "ID_LIKE="] {
        if let Some(line) = text.lines().find(|l| l.starts_with(key)) {
            ids.extend(
                line[key.len()..]
                    .trim_matches('"')
                    .split_whitespace()
                    .map(|s| s.to_ascii_lowercase()),
            );
        }
    }
    ids
}

/// The mark for this system: its own, a parent distribution's, or Tux.
pub fn mark_for(sys: &Sys, choice: LogoChoice) -> Option<&'static logos::Mark> {
    let find = |id: &str| logos::MARKS.iter().find(|m| m.id == id);
    match choice {
        LogoChoice::Off => None,
        LogoChoice::Nirux => find("nirux"),
        LogoChoice::Distro => distro_ids(sys)
            .iter()
            .map(|id| match id.as_str() {
                "archarm" | "archlinux" => "arch",
                "rhel" | "centos" => "fedora",
                other => other,
            })
            .find_map(|id| find(id).filter(|m| m.id != "nirux" && m.id != "linux"))
            .or_else(|| find("linux")),
    }
}

/// The mark's lines, coloured, all padded to the same width.
pub fn mark_lines(mark: &logos::Mark, style: &Style, colours: LogoColours) -> (Vec<String>, usize) {
    let width = mark
        .lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0);
    let (main, detail): (Rgb, Rgb) = match (colours, mark.colours) {
        (LogoColours::Distro, Some(pair)) => pair,
        _ => (style.palette.accent, style.palette.muted),
    };
    let mut out = Vec::new();
    for (line, tones) in mark.lines.iter().zip(mark.tones.iter()) {
        let tones: Vec<char> = tones.chars().collect();
        let mut painted = String::new();
        // Paint runs of the same tone together to keep the output small.
        let mut run = String::new();
        let mut run_tone = ' ';
        let flush = |painted: &mut String, run: &mut String, tone: char| {
            if run.is_empty() {
                return;
            }
            if tone == ' ' || run.trim().is_empty() {
                painted.push_str(run);
            } else {
                let rgb = if tone == '2' { detail } else { main };
                painted.push_str(&style.paint(run, rgb, false));
            }
            run.clear();
        };
        for (i, ch) in line.chars().enumerate() {
            let tone = if ch == ' ' {
                ' '
            } else {
                tones.get(i).copied().unwrap_or('1')
            };
            if tone != run_tone {
                flush(&mut painted, &mut run, run_tone);
                run_tone = tone;
            }
            run.push(ch);
        }
        flush(&mut painted, &mut run, run_tone);
        let pad = width - line.chars().count();
        painted.push_str(&" ".repeat(pad));
        out.push(painted);
    }
    (out, width)
}

/// Eight cells of the terminal's colours: normal on top, bright below. With
/// the NIRUX terminal integration these are the theme's colours.
pub fn palette_strip() -> String {
    let mut s = String::new();
    for i in 0..8 {
        s.push_str(&format!("\x1b[3{i};10{i}m▀▀▀"));
    }
    s.push_str("\x1b[0m");
    s
}

pub const PALETTE_STRIP_WIDTH: usize = 24;

/// Placeholder strings firmware writes when it has no real value.
fn junk(value: &str) -> bool {
    let v = value.trim().to_ascii_lowercase();
    v.is_empty()
        || v.len() < 2
        || [
            "to be filled by o.e.m.",
            "system product name",
            "system manufacturer",
            "default string",
            "not applicable",
            "not specified",
            "none",
            "unknown",
            "o.e.m.",
            "oem",
            "type1productconfigid",
            "sku",
            "123456789",
        ]
        .contains(&v.as_str())
        || v.chars().all(|c| c == '0' || c == 'x' || c == ' ')
}

fn vendor_name(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    for (needle, short) in [
        ("hewlett", "HP"),
        ("hp", "HP"),
        ("lenovo", "Lenovo"),
        ("dell", "Dell"),
        ("asustek", "ASUS"),
        ("asus", "ASUS"),
        ("micro-star", "MSI"),
        ("gigabyte", "Gigabyte"),
        ("acer", "Acer"),
        ("apple", "Apple"),
        ("framework", "Framework"),
        ("tuxedo", "TUXEDO"),
        ("system76", "System76"),
        ("microsoft", "Microsoft"),
        ("samsung", "Samsung"),
        ("toshiba", "Toshiba"),
        ("fujitsu", "Fujitsu"),
        ("razer", "Razer"),
        ("qemu", "QEMU"),
        ("innotek", "VirtualBox"),
        ("vmware", "VMware"),
    ] {
        if lower == needle
            || lower.starts_with(&format!("{needle} "))
            || lower.starts_with(needle) && needle.len() > 3
        {
            return short.to_string();
        }
    }
    raw.trim()
        .trim_end_matches(" Inc.")
        .trim_end_matches(" Co., Ltd.")
        .trim_end_matches(" Corporation")
        .to_string()
}

/// The machine model from DMI, e.g. "HP ZBook Fury 16 G9". Lenovo keeps the
/// marketing name in `product_version`; boards without a product name (many
/// desktops) fall back to the board.
pub fn host_model(sys: &Sys) -> Option<String> {
    let dmi = |name: &str| {
        sys.read(&format!("/sys/class/dmi/id/{name}"))
            .trim()
            .to_string()
    };
    let vendor = dmi("sys_vendor");
    let mut product = dmi("product_name");
    if vendor.to_ascii_lowercase().starts_with("lenovo") {
        let version = dmi("product_version");
        if !junk(&version) {
            product = version;
        }
    }
    let (vendor, product) = if junk(&product) {
        let board = dmi("board_name");
        if junk(&board) {
            return None;
        }
        (dmi("board_vendor"), board)
    } else {
        (vendor, product)
    };
    let vendor = if junk(&vendor) {
        String::new()
    } else {
        vendor_name(&vendor)
    };
    let product = product.split_whitespace().collect::<Vec<_>>().join(" ");
    if vendor.is_empty()
        || product
            .to_ascii_lowercase()
            .starts_with(&vendor.to_ascii_lowercase())
    {
        Some(product)
    } else {
        Some(format!("{vendor} {product}"))
    }
}

/// The init system, from PID 1's name (and OpenRC's run directory).
pub fn init_system(sys: &Sys) -> Option<String> {
    let comm = sys.read("/proc/1/comm").trim().to_string();
    let name = match comm.as_str() {
        "" => return None,
        "systemd" => "systemd",
        "runit" | "runit-init" => "runit",
        "s6-svscan" => "s6",
        "dinit" => "dinit",
        "openrc-init" => "OpenRC",
        "init" if sys.path("/run/openrc").exists() => "OpenRC",
        "init" if sys.path("/run/runit").exists() => "runit",
        "init" => "SysV init",
        other => other,
    };
    Some(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Fixture;

    #[test]
    fn settings_default_and_parse() {
        let fixture = Fixture::new("look-settings");
        let dir = fixture.root.join("nirufetch");
        assert_eq!(settings_in(&dir), Settings::default());
        fixture.write(
            "nirufetch/config.toml",
            "logo = \"off\"\nlogo_colors = \"distro\"\npalette = false\n\
             fields = [\n  \"cpu\", # first\n  \"OS\", \"bogus\", \"cpu\",\n]\n",
        );
        let s = settings_in(&dir);
        assert_eq!(s.logo, LogoChoice::Off);
        assert_eq!(s.logo_colours, LogoColours::Distro);
        assert!(!s.palette);
        assert_eq!(s.fields, Some(vec!["cpu".to_string(), "os".to_string()]));
        fixture.write(
            "nirufetch/config.toml",
            "logo = \"nirux\"\n[other]\nfields = [\"os\"]\n",
        );
        let s = settings_in(&dir);
        assert_eq!(s.logo, LogoChoice::Nirux);
        assert_eq!(s.fields, None);
    }

    #[test]
    fn marks_follow_os_release() {
        let fixture = Fixture::new("look-marks");
        let sys = fixture.sys();
        for (release, want) in [
            ("ID=debian\n", "debian"),
            ("ID=arch\n", "arch"),
            ("ID=void\n", "void"),
            ("ID=endeavouros\nID_LIKE=arch\n", "arch"),
            ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n", "ubuntu"),
            ("ID=rocky\nID_LIKE=\"rhel centos fedora\"\n", "fedora"),
            ("ID=gentoo\n", "linux"),
            ("", "linux"),
        ] {
            fixture.write("etc/os-release", release);
            assert_eq!(
                mark_for(&sys, LogoChoice::Distro).unwrap().id,
                want,
                "{release}"
            );
        }
        assert_eq!(mark_for(&sys, LogoChoice::Nirux).unwrap().id, "nirux");
        assert!(mark_for(&sys, LogoChoice::Off).is_none());
    }

    #[test]
    fn marks_are_consistent() {
        for mark in logos::MARKS {
            assert_eq!(mark.lines.len(), mark.tones.len(), "{}", mark.id);
            assert!(mark.lines.len() <= 12, "{} is too tall", mark.id);
            for line in mark.lines {
                assert!(line.chars().count() <= 20, "{} is too wide", mark.id);
            }
        }
    }

    #[test]
    fn plain_mark_lines_have_equal_width() {
        let style = Style::plain();
        let mark = logos::MARKS.iter().find(|m| m.id == "debian").unwrap();
        let (lines, width) = mark_lines(mark, &style, LogoColours::Theme);
        assert!(lines.iter().all(|l| l.chars().count() == width));
    }

    #[test]
    fn host_model_cleans_dmi() {
        let fixture = Fixture::new("look-host");
        let sys = fixture.sys();
        let set = |name: &str, value: &str| {
            fixture.write(&format!("sys/class/dmi/id/{name}"), &format!("{value}\n"))
        };
        set("sys_vendor", "HP");
        set("product_name", "HP Z2 Tower G5 Workstation");
        assert_eq!(host_model(&sys).unwrap(), "HP Z2 Tower G5 Workstation");
        set("sys_vendor", "LENOVO");
        set("product_name", "20XWCTO1WW");
        set("product_version", "ThinkPad X1 Carbon Gen 9");
        assert_eq!(host_model(&sys).unwrap(), "Lenovo ThinkPad X1 Carbon Gen 9");
        set("sys_vendor", "System manufacturer");
        set("product_name", "System Product Name");
        set("board_vendor", "ASUSTeK COMPUTER INC.");
        set("board_name", "ROG STRIX B550-F GAMING");
        assert_eq!(host_model(&sys).unwrap(), "ASUS ROG STRIX B550-F GAMING");
        set("board_name", "Default string");
        assert_eq!(host_model(&sys), None);
    }

    #[test]
    fn init_from_pid_one() {
        let fixture = Fixture::new("look-init");
        let sys = fixture.sys();
        assert_eq!(init_system(&sys), None);
        fixture.write("proc/1/comm", "systemd\n");
        assert_eq!(init_system(&sys).unwrap(), "systemd");
        fixture.write("proc/1/comm", "runit\n");
        assert_eq!(init_system(&sys).unwrap(), "runit");
        fixture.write("proc/1/comm", "init\n");
        assert_eq!(init_system(&sys).unwrap(), "SysV init");
    }
}
