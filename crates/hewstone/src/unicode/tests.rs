use super::Unicode;
use alloc::{format, string::String, vec::Vec};

fn nfc(unicode: &Unicode, text: &str) -> String {
    let mut out = String::new();
    unicode.normalize(text, &mut out);
    out
}

#[test]
fn letters_and_marks_become_one() {
    let unicode = Unicode::default();
    assert_eq!(nfc(&unicode, "cafe\u{301}"), "caf\u{e9}");
    assert_eq!(nfc(&unicode, "a\u{315}\u{300}"), "\u{e0}\u{315}");
    assert_eq!(nfc(&unicode, "\u{1100}\u{1161}\u{11a8}"), "\u{ac01}");
    assert_eq!(nfc(&unicode, "\u{212b}"), "\u{c5}");
    assert_eq!(nfc(&unicode, "\u{958}"), "\u{915}\u{93c}");
}

#[test]
fn what_a_reader_sees_as_one_counts_as_one() {
    let unicode = Unicode::default();
    for (text, count) in [
        ("", 0),
        ("abc", 3),
        ("e\u{301}x", 2),
        ("\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", 1),
        ("\u{1f1e9}\u{1f1ea}\u{1f1eb}", 2),
        ("\u{915}\u{94d}\u{937}\u{93f}", 2),
        ("\u{600}x", 1),
        ("\r\n", 1),
        ("\u{85}\u{301}", 2),
        ("\u{fffd}\u{200d}", 2),
    ] {
        assert_eq!(unicode.count_visible(text), count, "{text:?}");
    }
}

#[test]
fn names() {
    let unicode = Unicode::default();
    assert!(unicode.starts_name('\u{e9}') && unicode.starts_name('\u{4e2d}'));
    assert!(!unicode.starts_name('\u{301}') && unicode.continues_name('\u{301}'));
    assert!(!unicode.continues_name('\u{a0}') && !unicode.continues_name('\u{1f600}'));
}

fn file(name: &str) -> String {
    let folder = std::env::var("UCD").expect("UCD names the folder with the files of Unicode 15.0");
    std::fs::read_to_string(format!("{folder}/{name}")).unwrap()
}

fn text(codes: &str) -> String {
    codes
        .split_whitespace()
        .filter_map(|code| u32::from_str_radix(code, 16).ok().and_then(char::from_u32))
        .collect()
}

#[test]
#[ignore = "needs the test files of Unicode; CI fetches them"]
fn the_tests_of_unicode() {
    let unicode = Unicode::default();
    let mut lines = 0;
    for line in file("NormalizationTest.txt").lines().filter(|line| line.contains(';')) {
        let fields: Vec<String> = line.split(';').map(text).collect();
        for from in &fields[..3] {
            assert_eq!(nfc(&unicode, from), fields[1], "{line}");
        }
        lines += 1;
    }
    assert!(lines > 18_000);
    lines = 0;
    for line in file("GraphemeBreakTest.txt").lines().filter(|line| line.starts_with('\u{f7}')) {
        let line = line.split('#').next().unwrap().trim();
        // A surrogate cannot stand in a text.
        let codes = line.replace(['\u{f7}', '\u{d7}'], " ");
        let clusters = line.matches('\u{f7}').count() - 1;
        assert_eq!(unicode.count_visible(&text(&codes)), clusters, "{line}");
        lines += 1;
    }
    assert!(lines > 500);
}
