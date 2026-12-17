//! The licences of what the app carries besides its own code: the project's notice and the full
//! text of each third-party licence, built into the library itself, so every build (the desktop
//! app, the Android app's library) has them and About › Licenses shows them.

/// The project's notice (`NOTICE`): its licence and the third-party material and libraries.
pub const NOTICE: &str = include_str!("../../../NOTICE");

/// A third-party licence the app carries: whose work, what of it the app uses, its licence's name
/// and full text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Licence {
    pub name: &'static str,
    pub used_for: &'static str,
    pub kind: &'static str,
    pub text: &'static str,
}

/// The third-party licences, each set of icons by its own folder's licence
/// (`assets/icons/third_party/<set>/LICENSE`) and the interface's font by its own.
pub const THIRD_PARTY: &[Licence] = &[
    Licence {
        name: "Lucide",
        used_for: "interface icons",
        kind: "ISC (its icons from Feather also MIT)",
        text: include_str!("../../../assets/icons/third_party/lucide/LICENSE"),
    },
    Licence {
        name: "Tabler Icons",
        used_for: "interface icons",
        kind: "MIT",
        text: include_str!("../../../assets/icons/third_party/tabler/LICENSE"),
    },
    Licence {
        name: "Inter",
        used_for: "the interface's and text layers' font",
        kind: "SIL Open Font License 1.1",
        text: include_str!("../../../assets/fonts/Inter-OFL.txt"),
    },
];

/// What About › Licenses shows, paragraph by paragraph (an empty one a gap): the app's licence, the
/// notice, then each third-party licence under a heading, every word of each in its order.
pub fn paragraphs() -> Vec<String> {
    let app = format!("{} is licensed under the MIT License or the Apache License 2.0.", crate::APP_NAME);
    let mut out = vec![app, String::new()];
    out.extend(joined(NOTICE));
    for l in THIRD_PARTY {
        out.push(String::new());
        out.push(format!("{} ({}): {}", l.name, l.used_for, l.kind));
        out.push(String::new());
        out.extend(joined(l.text));
    }
    out
}

/// A text's lines with those wrapped by hand joined back into their paragraphs, for the page to wrap
/// to its own width: a line joins the one before when that one ran long (past [`WRAPPED`]
/// characters) and it doesn't start a list's item; blank lines stay as gaps.
fn joined(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for line in text.lines().map(str::trim_end) {
        let item = line.trim_start().starts_with(['-', '*', '•'])
            || line.trim_start().starts_with(|c: char| c.is_ascii_digit());
        match out.last_mut() {
            Some(last) if open && !line.is_empty() && !item => {
                last.push(' ');
                last.push_str(line.trim_start());
            }
            _ => out.push(line.to_owned()),
        }
        open = line.chars().count() > WRAPPED;
    }
    out
}

/// How long a line of a text wrapped by hand runs before its paragraph goes on in the next line.
const WRAPPED: usize = 60;

#[cfg(test)]
mod tests {
    use super::*;

    /// Every vendored icon set (a folder of `assets/icons/third_party`) with its licence's text.
    fn vendored_sets() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/third_party");
        let mut sets: Vec<(String, String)> = std::fs::read_dir(&dir)
            .expect("the vendored icon sets' folder")
            .filter_map(Result::ok)
            .filter(|e| e.path().is_dir())
            .map(|e| {
                let text = std::fs::read_to_string(e.path().join("LICENSE")).expect("each set keeps its licence");
                (e.file_name().to_string_lossy().into_owned(), text)
            })
            .collect();
        sets.sort();
        sets
    }

    #[test]
    fn every_vendored_icon_sets_licence_is_built_in_and_shown_whole() {
        // the ISC and MIT licences ask for their text in every copy: each set's licence in full in
        // the library and on About's Licenses page, every word in its order
        let sets = vendored_sets();
        assert!(sets.len() >= 2, "{sets:?}");
        let shown = paragraphs();
        let words: Vec<&str> = shown.iter().flat_map(|p| p.split_whitespace()).collect();
        for (set, text) in &sets {
            assert!(THIRD_PARTY.iter().any(|l| l.text == text.as_str()), "{set}'s licence isn't built in");
            let want: Vec<&str> = text.split_whitespace().collect();
            assert!(words.windows(want.len()).any(|w| w == want.as_slice()), "{set}'s licence isn't shown whole");
        }
        // a licence's paragraphs kept apart, the lines wrapped by hand joined in them (the MIT
        // licence's grant one paragraph, its notice condition another)
        let grant = shown
            .iter()
            .filter(|p| p.starts_with("Permission is hereby granted") && p.ends_with("following conditions:"));
        assert!(grant.count() >= 1, "Tabler's grant one paragraph");
        assert!(shown.iter().any(|p| p == "The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software."));
        // their names and licences headed, and the notice naming them first
        for name in ["Lucide", "Tabler Icons"] {
            assert!(shown.iter().any(|p| p.starts_with(name) && (p.contains("ISC") || p.contains("MIT"))), "{name}");
            assert!(NOTICE.contains(name), "{name} in the notice");
        }
        assert!(shown.iter().any(|p| p.contains("Copyright (c) 2026 Lucide Icons and Contributors")));
        assert!(shown.iter().any(|p| p.contains("Paweł Kuna")));
    }

    #[test]
    fn the_vendored_icons_are_exactly_those_the_icon_script_draws_from() {
        // only the icons used are kept (ATTRIBUTION.md): every SVG in a set's folder is one
        // tools/icons/draw_icons.py reads, and every one it reads is there (redrawn icons left
        // their sets' SVGs, and a set none of whose icons were used left its licence, behind)
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("tools/icons/draw_icons.py")).expect("draw_icons.py");
        let mut read: Vec<String> = script
            .split("vendored('")
            .skip(1)
            .filter_map(|rest| {
                let (set, rest) = rest.split_once('\'')?;
                let name = rest.strip_prefix(", '")?.split_once('\'')?.0;
                Some(format!("{set}/{name}.svg"))
            })
            .collect();
        read.sort();
        read.dedup();
        let mut kept: Vec<String> = Vec::new();
        for (set, _) in vendored_sets() {
            let dir = root.join("assets/icons/third_party").join(&set);
            for e in std::fs::read_dir(dir).expect("a set's folder").filter_map(Result::ok) {
                let file = e.file_name().to_string_lossy().into_owned();
                if file.ends_with(".svg") {
                    kept.push(format!("{set}/{file}"));
                }
            }
        }
        kept.sort();
        assert!(!read.is_empty());
        assert_eq!(kept, read, "the vendored SVGs against those the icon script reads");
    }

    #[test]
    fn the_release_bundles_and_the_android_app_carry_the_icon_sets_licence_files() {
        // beside the built-in texts, each desktop bundle (Windows, Linux, macOS) copies the licence
        // file of every set in the folder (each as LICENSE-<set>.txt), and the Android app's assets
        // take the folder; the release workflow packs each desktop bundle with its script
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let release = std::fs::read_to_string(root.join(".github/workflows/release.yml")).expect("release.yml");
        for script in ["packaging/windows/package.ps1", "packaging/linux/package.sh", "packaging/macos/package.sh"] {
            let text = std::fs::read_to_string(root.join(script)).expect("a packaging script");
            let copies: Vec<&str> =
                text.lines().filter(|l| l.contains("assets/icons/third_party") && l.contains("LICENSE-")).collect();
            assert_eq!(copies.len(), 1, "{script} copying the icon sets' licences: {copies:?}");
            assert!(text.contains("Inter-OFL.txt"), "{script} leaves out the font's licence");
            assert!(release.contains(script), "the release workflow doesn't run {script}");
        }
        assert!(!vendored_sets().is_empty());
        let gradle = std::fs::read_to_string(root.join("android/app/build.gradle.kts")).expect("build.gradle.kts");
        assert!(
            gradle.contains("resolve(\"assets/icons/third_party\")"),
            "the Android app's assets lack the icon sets' licences"
        );
    }
}
