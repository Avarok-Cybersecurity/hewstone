//! What the recorded cases in `js/test` cannot show: how the library itself behaves.

use hewstone::{write_expression_tree, write_json, write_references, MAX_DEPTH};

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

#[test]
fn depth_has_a_limit_that_is_the_same_for_every_kind_of_nesting() {
    for (open, close) in [("[", "]"), ("(", ")"), ("{a = ", "}"), ("\"x${", "}\""), ("f(", ")")] {
        let text = |depth| format!("{}1{}", open.repeat(depth), close.repeat(depth));
        let file = |depth| format!("a = {}", text(depth));
        assert!(json(&file(MAX_DEPTH)).is_ok(), "{open}");
        for depth in [MAX_DEPTH + 1, MAX_DEPTH * 50] {
            let error = json(&file(depth)).unwrap_err();
            assert!(error.contains("Nested more than 5000 levels deep."), "{open}: {error}");
            let error = write_references(&text(depth), &mut Vec::new()).unwrap_err();
            assert!(error.message("t").contains("Nested more than 5000"), "{open}: {error}");
        }
        assert!(write_references(&text(MAX_DEPTH), &mut Vec::new()).is_ok(), "{open}");
    }
}

#[test]
fn trees_and_references_are_added_to_what_is_there() {
    let mut out = b"before ".to_vec();
    write_references("a.b + c[0]", &mut out).unwrap();
    let references = r#"before [{"value":"a.b","startPosition":0,"endPosition":3},{"value":"c.0","startPosition":6,"endPosition":10}]"#;
    assert_eq!(String::from_utf8(out).unwrap(), references);
    let mut out = b"before ".to_vec();
    write_expression_tree("1", &mut out).unwrap();
    let tree = r#"before {"children":[],"type":"literalValue","meta":{"type":"number","value":"1"},"range":{"start":{"line":0,"column":0,"byte":0},"end":{"line":0,"column":1,"byte":1}}}"#;
    assert_eq!(String::from_utf8(out).unwrap(), tree);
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
