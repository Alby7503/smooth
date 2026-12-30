//! Plugins: programs of other people that say what an island shows. They only send words; Smooth paints them.
use crate::i18n::tr;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::Mutex;

/// The names met so far. An id is a place in this list, so that an island stays as small as a number.
static NAMES: Mutex<Vec<&'static str>> = Mutex::new(vec![]);
/// What it is in the settings: `plugin:name`.
const PREFIX: &str = "plugin:";
const ROWS: usize = 50;
/// Of a chart. A panel is not wide enough to tell more of them apart.
const POINTS: usize = 120;
/// Every word that is understood here, with the way to it, as in `needs` and in `errors.txt`. What one of them means never changes: docs/PLUGINS.md.
const WORDS: &[&str] = &["icon", "text", "panel", "panel.title", "panel.sub", "panel.chart", "panel.url", "panel.id"];

/// A plugin, by the name of its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Id(u16);
impl Id {
    /// Only letters, digits, `-` and `_`: the name becomes part of a path.
    pub fn new(folder: &str) -> Option<Id> {
        if !(1..=64).contains(&folder.len()) || !folder.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return None;
        }
        // To Windows it is the same folder either way.
        let name = folder.to_ascii_lowercase();
        let mut all = NAMES.lock().unwrap();
        let n = all.iter().position(|x| **x == name).unwrap_or_else(|| {
            all.push(name.leak());
            all.len() - 1
        });
        Some(Id(n.try_into().ok()?))
    }
    pub fn name(self) -> &'static str {
        NAMES.lock().unwrap()[self.0 as usize]
    }
    pub fn number(self) -> usize {
        self.0 as usize
    }
    pub fn at(number: usize) -> Option<Id> {
        (number < NAMES.lock().unwrap().len()).then_some(Id(number as u16))
    }
}
impl From<Id> for String {
    fn from(i: Id) -> String {
        format!("{PREFIX}{}", i.name())
    }
}
impl TryFrom<String> for Id {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Id, Self::Error> {
        s.strip_prefix(PREFIX).and_then(Id::new).ok_or("not a plugin")
    }
}

/// `plugin.toml`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// The program and what it is told.
    #[serde(default)]
    pub command: Vec<String>,
}
/// Or what is wrong with it.
pub fn manifest(id: Id, text: &str) -> Result<Manifest, String> {
    /// The words it is no use without. They are read before the rest, which a newer plugin may write in a way that is not understood here.
    #[derive(Deserialize)]
    struct Needs {
        #[serde(default)]
        needs: Vec<String>,
    }
    let wrong = |e: toml::de::Error| format!("plugin.toml: {}", e.message());
    let missing: Vec<_> = toml::from_str::<Needs>(text).map_err(wrong)?.needs.into_iter().filter(|w| !WORDS.contains(&w.as_str())).collect();
    if !missing.is_empty() {
        return Err(format!("{}: {}", tr("Needs a newer version of Smooth"), missing.join(", ")));
    }
    let mut m: Manifest = toml::from_str(text).map_err(wrong)?;
    if m.command.first().is_none_or(|c| c.is_empty()) {
        return Err(tr("plugin.toml names no command").into());
    }
    clean(&mut m.name, 40);
    clean(&mut m.about, 120);
    if m.name.trim().is_empty() {
        m.name = id.name().into();
    }
    Ok(m)
}

/// What a plugin wants to be seen. Every message replaces the one before.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    /// An emoji, or a glyph of Segoe Fluent Icons.
    pub icon: String,
    pub text: String,
    /// The `panel`.
    pub rows: Vec<Row>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub title: String,
    pub sub: String,
    /// From 0 to 1, the oldest first. One number is a bar, more of them are a line.
    pub chart: Vec<f32>,
    /// Opened by a click.
    pub url: String,
    /// Without an address: what the plugin is told when it is clicked.
    pub id: String,
}

type Object = Map<String, Value>;

/// Reads one line; `None` when it says nothing about the island.
pub fn face(line: &str) -> Option<Face> {
    read(line).0
}
/// The same, and what in it was of no use. The plugin may be newer than this program, so that costs only itself and never the rest of the line.
/// Nothing is guessed at, such as a number for a text: what works once would have to work for good.
pub fn read(line: &str) -> (Option<Face>, Vec<String>) {
    let mut unused = vec![];
    let f = match serde_json::from_str::<Object>(line.trim_start_matches('\u{feff}')) {
        Err(e) => {
            unused.push(format!("a line that is no message: {e}"));
            None
        }
        // Only words from later: that is not the state of the island, which stays as it is.
        Ok(o) if !o.is_empty() && !o.keys().any(|k| WORDS.contains(&k.as_str())) => {
            unused.extend(o.into_iter().map(|w| w.0));
            None
        }
        Ok(mut o) => {
            let mut f = Face { icon: take(&mut o, "icon", &mut unused), text: take(&mut o, "text", &mut unused), rows: vec![] };
            clean(&mut f.icon, 12);
            clean(&mut f.text, 40);
            let panel: Vec<Value> = take(&mut o, "panel", &mut unused);
            f.rows = panel.into_iter().take(ROWS).filter_map(|v| row(v, &mut unused)).collect();
            unused.extend(o.into_iter().map(|w| w.0));
            Some(f)
        }
    };
    unused.iter_mut().for_each(|w| clean(w, 160));
    (f, unused)
}
fn row(v: Value, unused: &mut Vec<String>) -> Option<Row> {
    let Value::Object(mut o) = v else {
        unused.push(format!("panel: {v}"));
        return None;
    };
    // There is only one kind so far. Of another one nothing is shown, rather than an empty row.
    if let Some(kind) = o.remove("kind").filter(|k| !k.is_null()) {
        unused.push(format!("panel.{}", kind.as_str().unwrap_or("kind")));
        return None;
    }
    let mut r = Row { title: take(&mut o, "panel.title", unused), sub: take(&mut o, "panel.sub", unused), ..Default::default() };
    clean(&mut r.title, 160);
    clean(&mut r.sub, 160);
    for v in take::<Vec<Value>>(&mut o, "panel.chart", unused).into_iter().filter(|v| !v.is_null()) {
        match v.as_f64() {
            Some(n) => r.chart.push(n.clamp(0.0, 1.0) as f32),
            None => unused.push(format!("panel.chart: {v}")),
        }
    }
    r.chart.drain(..r.chart.len().saturating_sub(POINTS));
    r.id = take(&mut o, "panel.id", unused);
    r.url = take(&mut o, "panel.url", unused);
    // Titles and addresses often come from the web, and Windows would start a program as readily as a page.
    if !r.url.is_empty() && (!(r.url.starts_with("https://") || r.url.starts_with("http://")) || r.url.contains(|c: char| c.is_control() || c.is_whitespace())) {
        unused.push("panel.url: not a web page".into());
        r.url.clear();
    }
    unused.extend(o.into_iter().map(|w| format!("panel.{}", w.0)));
    Some(r)
}
/// Takes a word out of an object. `null` is as good as nothing, and so is anything else than what the word stands for.
fn take<T: DeserializeOwned + Default>(o: &mut Object, word: &str, unused: &mut Vec<String>) -> T {
    let v = o.remove(word.rsplit('.').next().unwrap_or(word)).filter(|v| !v.is_null());
    v.map_or(Ok(T::default()), serde_json::from_value).unwrap_or_else(|e| {
        unused.push(format!("{word}: {e}"));
        T::default()
    })
}
fn clean(s: &mut String, most: usize) {
    *s = s.chars().take(most).map(|c| if c.is_control() { ' ' } else { c }).collect();
}

/// The line that tells a plugin what was clicked.
pub fn click(id: &str) -> String {
    serde_json::json!({ "click": id }).to_string() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_folders_and_nothing_else() {
        let a = Id::new("Builds").unwrap();
        assert_eq!((Id::new("builds"), a.name(), Id::at(a.number())), (Some(a), "builds", Some(a)));
        assert_ne!(Id::new("other"), Some(a));
        for bad in ["", "..", "a/b", "a\\b", "C:", "a b", &"x".repeat(65)] {
            assert_eq!(Id::new(bad), None, "{bad}");
        }
        assert_eq!(Id::at(60_000), None);
    }
    #[test]
    fn a_manifest_needs_a_command() {
        let id = Id::new("builds").unwrap();
        let m = manifest(id, "command = [\"python\", \"main.py\"]").unwrap();
        assert_eq!((m.name.as_str(), m.command.len()), ("builds", 2));
        assert_eq!(manifest(id, "name = \"CI\"\ncommand = [\"x\"]").unwrap().name, "CI");
        for bad in ["", "name = \"x\"", "command = []", "command = [\"\"]", "command = \"x\"", "not toml ["] {
            assert!(manifest(id, bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn a_line_becomes_a_face() {
        let f = face("\u{feff}{\"icon\":\"🔨\",\"text\":\"3\\nbuilds\",\"panel\":[{\"title\":\"main\",\"url\":\"https://x.y/1\"},{\"title\":\"b\",\"id\":\"7\"}],\"new\":1}").unwrap();
        assert_eq!((f.icon.as_str(), f.text.as_str(), f.rows.len()), ("🔨", "3 builds", 2));
        assert_eq!((f.rows[0].url.as_str(), f.rows[1].id.as_str()), ("https://x.y/1", "7"));
        assert_eq!(face("Traceback (most recent call last):"), None);
        assert_eq!(face(&format!("{{\"text\":\"{}\"}}", "ż".repeat(500))).unwrap().text.chars().count(), 40);
    }
    #[test]
    fn a_chart_keeps_its_newest_numbers_between_0_and_1() {
        let chart = |list: &str| Some(face(&format!("{{\"panel\":[{{\"chart\":{list}}}]}}"))?.rows.remove(0).chart);
        assert_eq!(chart("[-3, 0.5, 1, 72, 1e300]"), Some(vec![0.0, 0.5, 1.0, 1.0, 1.0]));
        assert_eq!(chart("[]"), Some(vec![]));
        assert_eq!(chart("[0.1, \"a\", null, 0.3]"), Some(vec![0.1, 0.3]));
        let long = chart(&format!("[{}0.25]", "1,".repeat(500))).unwrap();
        assert_eq!((long.len(), long.last()), (POINTS, Some(&0.25)));
    }
    /// Whoever has this version keeps it for as long as they like, and meets plugins that were written after it. So this test may grow, but nothing in it may change.
    #[test]
    fn what_comes_later_costs_only_itself() {
        let main = |line: &str| {
            let (f, unused) = read(line);
            let f = f.unwrap();
            assert_eq!((f.text.as_str(), f.rows.last().map(|r| r.title.as_str())), ("2 builds", Some("main")), "{line}");
            assert_eq!(unused.len(), 1, "{line}: {unused:?}");
            (f.rows.len(), unused[0].split(':').next().unwrap().to_string())
        };
        for (line, rows, unused) in [
            (r#"{"text":"2 builds","tone":"bad","panel":[{"title":"main"}]}"#, 1, "tone"),
            (r#"{"text":"2 builds","panel":[{"title":"main","switch":true}]}"#, 1, "panel.switch"),
            // Not an empty row.
            (r#"{"text":"2 builds","panel":[{"kind":"picture","frames":["a.png"]},{"title":"main"}]}"#, 1, "panel.picture"),
            (r#"{"text":"2 builds","panel":["dev",{"title":"main"}]}"#, 1, "panel"),
            (r#"{"text":"2 builds","panel":[{"title":7},{"title":"main"}]}"#, 2, "panel.title"),
            (r#"{"text":"2 builds","panel":[{"title":"main","chart":[0.1,"?",0.3]}]}"#, 1, "panel.chart"),
            (r#"{"text":"2 builds","panel":[{"title":"main","chart":{"day":[0.1]}}]}"#, 1, "panel.chart"),
            (r#"{"icon":{"dark":"a.png"},"text":"2 builds","panel":[{"title":"main"}]}"#, 1, "icon"),
        ] {
            assert_eq!(main(line), (rows, unused.into()), "{line}");
        }
        // An island that is told something else keeps what it says. An empty one is a state too.
        assert_eq!(read(r#"{"tell":{"title":"Done"}}"#), (None, vec!["tell".into()]));
        assert_eq!(read("{}"), (Some(Face::default()), vec![]));
        // PowerShell writes a value that is missing like this.
        assert_eq!(read(r#"{"text":null,"panel":[{"kind":null,"title":null}]}"#), (Some(Face { rows: vec![Row::default()], ..Default::default() }), vec![]));
        let long = read(&format!("{{\"text\":\"2 builds\",\"{}\\n\":1}}", "x".repeat(9999))).1;
        assert!(long[0].len() < 200 && !long[0].contains('\n'));
    }
    #[test]
    fn a_plugin_can_say_what_it_is_no_use_without() {
        let id = Id::new("builds").unwrap();
        assert!(manifest(id, "command = [\"x\"]\nneeds = [\"text\", \"panel.chart\"]").is_ok());
        // Whatever else is written in a new way, this is what people should read.
        for new in ["command = [\"x\"]", "command = { arm64 = \"x\" }", "every = \"10m\""] {
            assert!(manifest(id, &format!("needs = [\"text\", \"panel.picture\"]\n{new}")).unwrap_err().ends_with("Smooth: panel.picture"), "{new}");
        }
    }
    #[test]
    fn a_click_opens_pages_and_never_programs() {
        for bad in ["C:\\\\Windows\\\\System32\\\\calc.exe", "file:///c:/x.exe", "ms-settings:", "javascript:1", "https://a b"] {
            assert_eq!(face(&format!("{{\"panel\":[{{\"url\":\"{bad}\"}}]}}")).unwrap().rows[0].url, "", "{bad}");
        }
    }
    #[test]
    fn a_click_is_one_line() {
        assert_eq!(click("a\"\nb"), "{\"click\":\"a\\\"\\nb\"}\n");
    }
}
