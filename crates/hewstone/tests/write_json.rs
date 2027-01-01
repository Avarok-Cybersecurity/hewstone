//! What the recorded cases in `js/test` cannot show: how the library itself behaves.

use hewstone::{write_json, MAX_DEPTH};

fn json(text: &str) -> Result<String, String> {
    let mut out = Vec::new();
    write_json(text, &mut out).map_err(|error| error.message("t"))?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn a_file_of_each_kind_of_thing() {
    let text = "b = [1, 2.50, true, null, var.a]\na = \"x${y}z\"\nblock \"l\" \"m\" {\n  c = <<-E\n    one\n      two\n  E\n}\nblock \"l\" \"m\" {}\n";
    assert_eq!(
        json(text).unwrap(),
        r#"{"a":"x${y}z","b":[1,2.50,true,null,"${var.a}"],"block":{"l":{"m":[{"c":"one\n  two\n"},{}]}}}"#
    );
}

#[test]
fn it_adds_to_what_is_there() {
    let mut out = b"before ".to_vec();
    write_json("b = 1\na = 2\nc {\n}\n", &mut out).unwrap();
    assert_eq!(out, br#"before {"a":2,"b":1,"c":[{}]}"#);
}

/// Without optimisation a level takes more of the stack than the 2 MB of a test thread allow.
fn with_stack(work: fn()) {
    std::thread::Builder::new().stack_size(64 << 20).spawn(work).unwrap().join().unwrap();
}

#[test]
fn depth_has_a_limit_that_is_the_same_for_every_kind_of_nesting() {
    with_stack(|| {
        for (open, close) in [("[", "]"), ("(", ")"), ("{a = ", "}"), ("\"${", "}\""), ("f(", ")")]
        {
            let text = |depth| format!("a = {}1{}", open.repeat(depth), close.repeat(depth));
            assert!(json(&text(MAX_DEPTH / 2 - 1)).is_ok(), "{open}");
            let error = json(&text(MAX_DEPTH * 50)).unwrap_err();
            assert!(error.contains("Nested more than 1000 levels deep."), "{open}: {error}");
        }
    });
}

#[test]
fn numbers_that_would_fill_the_memory_are_answered_at_once() {
    for text in ["a = {1e646456992 = 1}", "a = \"x${1e646456992}\""] {
        assert!(json(text).unwrap_err().ends_with("would need more than 4096 digits."));
    }
    assert_eq!(json("a = 1e646456992").unwrap(), r#"{"a":1e646456992}"#);
}

#[test]
fn every_beginning_of_a_text_has_an_answer() {
    let text = "a = {b = [for x in y : x if z...], \"${c}é\" = 1.5e3}\nd \"e\" {\n f = <<E\n${~if g~}h${i}\nE\n /* j */ k = l ? -m[0].*.n : !o(p...)\n}\n";
    let ends = text.char_indices().map(|(at, _)| at);
    for end in ends {
        match json(&text[..end]) {
            Ok(json) => assert!(json.starts_with('{') && json.ends_with('}')),
            Err(error) => assert!(error.len() > "parse config: []".len(), "{end}: {error}"),
        }
    }
}
