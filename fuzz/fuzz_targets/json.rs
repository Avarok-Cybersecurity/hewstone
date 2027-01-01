//! Any text: JSON that another reader accepts, or an error that says something. The two readers inside
//! agree on what is valid: when the first one refuses a text, the second one finds the reason.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let mut json = Vec::new();
    match hewstone::write_json(text, &mut json) {
        Ok(()) => {
            // The JSON reader has a limit of its own for depth.
            let read = serde_json::from_slice::<serde_json::Value>(&json);
            assert!(
                read.as_ref().is_ok_and(|json| json.is_object())
                    || read.is_err_and(|error| error.to_string().contains("recursion limit"))
            );
            assert!(
                json.len() <= 64 + text.len() * 4200,
                "{} bytes out of {}",
                json.len(),
                text.len()
            );
        }
        Err(error) => {
            let message = error.message("t");
            assert!(!message.ends_with(": []"), "no reason: {message}");
        }
    }
});
