//! This phone's copy of the budget, so the app opens to the last known month, and the changes not yet saved, so
//! none is lost with the app. iOS keeps it unreadable while the phone is locked, it's left out of backups, and it
//! goes when the person signs out. Everything here blocks on the disk.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::house::House;
use crate::live::Save;
use crate::model::{Accounts, Choice, Me, Overview, Plan, Purchases, Rules};

/// Everything but the purchases, which are long and kept beside it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Views {
    /// What the Household's reads were at.
    pub tag: String,
    /// When that was last true, in Unix seconds.
    pub at: u64,
    pub me: Option<Me>,
    pub months: Vec<String>,
    pub overviews: HashMap<String, Overview>,
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub rules: Option<Rules>,
    #[serde(default)]
    pub plan: Option<Plan>,
    #[serde(default)]
    pub accounts: Option<Accounts>,
    #[serde(default)]
    pub house: Option<House>,
    #[serde(default)]
    pub banks: Option<crate::banks::Banks>,
    #[serde(default)]
    pub lenses: Option<Vec<crate::lens::Saved>>,
    /// Spending's charts, with no filter on.
    #[serde(default)]
    pub spent: Vec<crate::explore::Got>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Copy {
    pub views: Views,
    pub purchases: Option<Purchases>,
    pub saves: Vec<Save>,
}

const VIEWS: &str = "views.json";
const PURCHASES: &str = "purchases.json";
const CHART: &str = "chart";
const SAVES: &str = "saves.json";

/// The sign-in the copy belongs to. Work left over from an earlier one writes nothing.
static SESSION: Mutex<u64> = Mutex::new(0);

fn dir() -> Option<PathBuf> {
    if cfg!(test) || rune::is_headless() {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Budgy"))
}

/// A new sign-in, or a launch: what's written from here on is its own.
pub fn begin() -> u64 {
    let mut now = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    *now += 1;
    *now
}

/// Take the copy off the phone, and let nothing under way put it back.
pub fn clear() {
    let mut now = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    *now += 1;
    if let Some(dir) = dir()
        && let Err(e) = std::fs::remove_dir_all(&dir)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("couldn't clear this phone's copy: {}", e.kind());
    }
}

/// Each part by itself: one an older build kept in other words is asked for again, and the rest still shows.
fn parts(mut v: serde_json::Value) -> Views {
    fn part<T: DeserializeOwned>(v: &mut serde_json::Value, key: &str) -> Option<T> {
        serde_json::from_value(v.get_mut(key)?.take()).ok()
    }
    let overviews: HashMap<String, serde_json::Value> = part(&mut v, "overviews").unwrap_or_default();
    let overviews: HashMap<String, Overview> = overviews.into_iter().filter_map(|(m, o)| Some((m, serde_json::from_value(o).ok()?))).collect();
    Views {
        tag: part(&mut v, "tag").unwrap_or_default(),
        at: part(&mut v, "at").unwrap_or_default(),
        me: part(&mut v, "me"),
        months: part(&mut v, "months").unwrap_or_default(),
        overviews,
        choices: part(&mut v, "choices").unwrap_or_default(),
        rules: part(&mut v, "rules").flatten(),
        plan: part(&mut v, "plan").flatten(),
        accounts: part(&mut v, "accounts").flatten(),
        house: part(&mut v, "house").flatten(),
        banks: part(&mut v, "banks").flatten(),
        lenses: part(&mut v, "lenses").flatten(),
        spent: part(&mut v, "spent").unwrap_or_default(),
    }
}

pub fn load() -> Copy {
    dir().map(|d| load_in(&d)).unwrap_or_default()
}

fn load_in(dir: &Path) -> Copy {
    // One an older build wrote, or cut short, is no copy: the server has it all.
    fn read<T: DeserializeOwned>(path: PathBuf) -> Option<T> {
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }
    Copy {
        views: read(dir.join(VIEWS)).map(parts).unwrap_or_default(),
        purchases: read(dir.join(PURCHASES)),
        saves: read(dir.join(SAVES)).unwrap_or_default(),
    }
}

/// Which of Overview's charts was last shown.
pub fn keep_chart(tab: usize) {
    if let Some(dir) = dir() {
        let _ = write_in(&dir, CHART, tab.to_string().as_bytes());
    }
}

pub fn chart() -> usize {
    dir().and_then(|d| std::fs::read_to_string(d.join(CHART)).ok()).and_then(|x| x.parse().ok()).unwrap_or(0)
}

/// A choice of how a screen shows, kept under its own name.
pub fn keep_flag(name: &str, on: bool) {
    if let Some(dir) = dir() {
        let _ = write_in(&dir, name, if on { b"1" } else { b"0" });
    }
}

/// The same, for one of a few.
pub fn keep_small(name: &str, x: u8) {
    if let Some(dir) = dir() {
        let _ = write_in(&dir, name, x.to_string().as_bytes());
    }
}

pub fn small(name: &str) -> u8 {
    dir().and_then(|d| std::fs::read_to_string(d.join(name)).ok()).and_then(|x| x.parse().ok()).unwrap_or(0)
}

/// Light or dark is the phone's, not the person's: it stays when they sign out.
fn shade_at() -> Option<PathBuf> {
    Some(dir()?.with_file_name("Budgy-shade"))
}

pub fn keep_shade(to: u8) {
    if let Some(at) = shade_at() {
        let _ = at.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(at, [to]);
    }
}

pub fn shade() -> u8 {
    shade_at().and_then(|p| std::fs::read(p).ok()).and_then(|x| x.first().copied()).unwrap_or(0)
}

pub fn flag(name: &str) -> bool {
    dir().and_then(|d| std::fs::read(d.join(name)).ok()).is_some_and(|x| x == b"1")
}

pub fn keep_views(session: u64, v: &Views) {
    keep(session, VIEWS, v);
}

#[cfg_attr(test, allow(dead_code))]
pub fn keep_purchases(session: u64, p: &Purchases) {
    keep(session, PURCHASES, p);
}

pub fn keep_saves(session: u64, saves: &[Save]) {
    keep(session, SAVES, &saves);
}

fn keep<T: Serialize>(session: u64, name: &str, what: &T) {
    let Some(dir) = dir() else { return };
    let Ok(bytes) = serde_json::to_vec(what) else { return };
    let now = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    if *now == session
        && let Err(e) = write_in(&dir, name, &bytes)
    {
        eprintln!("couldn't keep {name}: {}", e.kind());
    }
}

/// Whole or not at all.
fn write_in(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    if !dir.is_dir() {
        std::fs::create_dir_all(dir)?;
        protect(dir);
    }
    let (new, path) = (dir.join(format!("{name}.new")), dir.join(name));
    std::fs::write(&new, bytes)?;
    std::fs::rename(new, path)
}

/// Unreadable while the phone is locked (files made in it take after it), and not in backups.
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
fn protect(dir: &Path) {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSString, NSURL};

    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {
        static NSFileProtectionKey: &'static NSString;
        static NSFileProtectionComplete: &'static NSString;
        static NSURLIsExcludedFromBackupKey: &'static NSString;
    }
    let path = NSString::from_str(&dir.to_string_lossy());
    let done = unsafe {
        let attributes: Retained<AnyObject> =
            msg_send![class!(NSDictionary), dictionaryWithObject: NSFileProtectionComplete, forKey: NSFileProtectionKey];
        let files: Retained<AnyObject> = msg_send![class!(NSFileManager), defaultManager];
        let none = std::ptr::null_mut::<*mut AnyObject>();
        let locked: Bool = msg_send![&*files, setAttributes: &*attributes, ofItemAtPath: &*path, error: none];
        let url: Retained<NSURL> = msg_send![class!(NSURL), fileURLWithPath: &*path];
        let yes: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: Bool::YES];
        let kept_out: Bool = msg_send![&*url, setResourceValue: &*yes, forKey: NSURLIsExcludedFromBackupKey, error: none];
        locked.as_bool() && kept_out.as_bool()
    };
    if !done {
        eprintln!("iOS didn't take the copy's protection");
    }
}

#[cfg(not(target_os = "ios"))]
fn protect(_: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// As each update leaves it: a part in an older build's words is asked for again, and the rest opens.
    #[test]
    fn an_older_builds_copy_still_opens_with_what_it_has() {
        let d = crate::state::State::demo();
        let v = Views { tag: "t".into(), months: d.months.clone(), overviews: d.views.clone(), plan: d.plan.clone(), accounts: d.accounts.clone(), ..Views::default() };
        let mut old = serde_json::to_value(&v).unwrap();
        for o in old["overviews"].as_object_mut().unwrap().values_mut() {
            o.as_object_mut().unwrap().remove("rings");
        }
        old["accounts"]["today"] = 7.into();
        let got = parts(old);
        assert!(got.overviews.is_empty() && got.accounts.is_none() && got.months == d.months && got.plan == d.plan);
    }

    #[test]
    fn the_copy_comes_back_whole_and_a_broken_one_not_at_all() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("Budgy");
        assert_eq!(load_in(&dir), Copy::default());
        let v = Views { tag: "\"1.4.2026-12-18\"".into(), at: 7, months: vec!["2026-12".into()], ..Views::default() };
        let p: Purchases = serde_json::from_str(include_str!("demo/purchases.json")).unwrap();
        let saves = vec![Save::Move { id: "a".into(), store: "Luna Tacos".into(), to: Some("Kids".into()), was: None }];
        write_in(&dir, VIEWS, &serde_json::to_vec(&v).unwrap()).unwrap();
        write_in(&dir, PURCHASES, &serde_json::to_vec(&p).unwrap()).unwrap();
        write_in(&dir, SAVES, &serde_json::to_vec(&saves).unwrap()).unwrap();
        assert_eq!(load_in(&dir), Copy { views: v, purchases: Some(p), saves });
        std::fs::write(dir.join(PURCHASES), b"{\"today\":").unwrap();
        assert_eq!(load_in(&dir).purchases, None);
    }
}
