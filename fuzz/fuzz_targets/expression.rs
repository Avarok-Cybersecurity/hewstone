//! Any text as an expression: a tree and references that another reader accepts, or an error that says something.
//! Both functions agree on what is valid, and an expression is valid as the value of an argument
//! too, which gives JSON that the other reader accepts.
#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::Value;

fuzz_target!(|text: &str| {
    let (mut tree, mut references) = (Vec::new(), Vec::new());
    let written = hewstone::write_expression_tree(text, &mut tree);
    let found = hewstone::write_references(text, &mut references);
    if let Err(error) = &written {
        let message = error.message("t");
        assert!(message.contains(": ") && !message.ends_with(": "), "no reason: {message}");
        if message.contains("The tree of this expression") {
            return;
        }
        assert_eq!(found.unwrap_err().message("t"), message);
        return;
    }
    assert!(found.is_ok());
    // The JSON reader has a limit of its own for depth.
    match serde_json::from_slice::<Value>(&tree) {
        Ok(tree) => assert!(tree["range"]["end"]["byte"]
            .as_u64()
            .is_some_and(|end| end <= text.len() as u64)),
        Err(error) => assert!(error.to_string().contains("recursion limit"), "{error}"),
    }
    for reference in serde_json::from_slice::<Vec<Value>>(&references).unwrap() {
        let place = |name: &str| reference[name].as_u64().unwrap() as usize;
        assert!(text
            .get(place("startPosition")..place("endPosition"))
            .is_some_and(|text| !text.is_empty()));
    }
    // In parentheses line ends are white space, as they are around an expression.
    let mut json = Vec::new();
    let file = format!("a = ({}\n)\n", text.strip_prefix('\u{feff}').unwrap_or(text));
    match hewstone::write_json(&file, &mut json) {
        Ok(()) => assert!(
            match serde_json::from_slice::<Value>(&json) {
                Ok(json) => json.get("a").is_some(),
                Err(error) => error.to_string().contains("recursion limit"),
            },
            "no JSON with the argument"
        ),
        Err(error) => {
            let message = error.message("t");
            let other = ["convert to HCL", "4096 digits", "Nested more than"];
            assert!(other.iter().any(|reason| message.contains(reason)), "{message}");
        }
    }
});
