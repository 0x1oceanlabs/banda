//! The glue holds no logic (ADR 0202, decision 4; #4307): `unsafe` is
//! allowed in this crate alone of the link's two, so what it may hold is
//! kept to what cannot be elsewhere. Each function of `src/lib.rs` is an
//! export of UniFFI's or a listener's method handed on, and none decides
//! anything: what the link does is `banda-link`'s, which takes the
//! workspace's lints.

fn code(file: &str) -> String {
    let path = format!("{}/src/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap();
    // Comments say words the code may not.
    (text.lines())
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// How many lines of `code` start with `word`, after their indent.
fn starting(code: &str, word: &str) -> usize {
    (code.lines())
        .filter(|line| line.trim_start().starts_with(word))
        .count()
}

#[test]
fn the_glue_decides_nothing() {
    let glue = code("lib.rs");
    for word in ["if ", "while ", "for ", "loop", "static ", "const ", "let "] {
        assert_eq!(
            starting(&glue, word),
            0,
            "src/lib.rs has a line that starts with {word:?}: logic is banda-link's"
        );
    }
    for word in [
        "Mutex",
        "tokio",
        "spawn",
        "unsafe {",
        "unsafe(",
        "unsafe fn",
        "std::thread",
    ] {
        assert!(
            !glue.contains(word),
            "src/lib.rs names {word}: state and work are banda-link's"
        );
    }
    // The one `match` says the link's error in this crate's words.
    assert_eq!(glue.matches("match ").count(), 1, "one match, the error's");
}

#[test]
fn each_function_is_an_export_or_a_listeners_method() {
    let glue = code("lib.rs");
    let lines: Vec<&str> = glue.lines().collect();
    let mut exports = 0;
    for (at, line) in lines.iter().enumerate() {
        if !line.starts_with("pub fn ") {
            continue;
        }
        assert_eq!(
            lines[at - 1],
            "#[uniffi::export]",
            "{line} is no export of UniFFI's"
        );
        assert!(line.starts_with("pub fn link_"), "{line} is not the link's");
        exports += 1;
    }
    assert!(exports >= 10, "the exports are read: {exports}");
    // Indented functions are methods: the listener's three, declared and
    // handed on, and the error's `from`.
    assert_eq!(starting(&glue, "fn on_"), 6);
    assert_eq!(starting(&glue, "fn "), 7);
    assert_eq!(starting(&glue, "pub fn "), exports);
}

#[test]
fn android_has_its_one_function() {
    let android = code("android.rs");
    assert_eq!(android.matches("fn ").count(), 1);
    assert_eq!(
        android.matches("unsafe").count(),
        2,
        "its name and its one call"
    );
}
