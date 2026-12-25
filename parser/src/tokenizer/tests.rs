use super::*;

fn tokens(source: &str) -> Vec<(TokenKind, String, i32, i32, i32)> {
    let mut tokenizer = Tokenizer::new(source.as_bytes());
    let mut tokens = Vec::new();
    while tokenizer.advance() {
        let token = *tokenizer.current();
        let text = tokenizer.current_text_lossy().into_owned();
        tokens.push((token.kind, text, token.line, token.column, token.end_column));
    }
    tokens
}

fn errors(source: &str) -> Vec<String> {
    let mut tokenizer = Tokenizer::new(source.as_bytes());
    while tokenizer.advance() {}
    tokenizer
        .take_diagnostics()
        .into_iter()
        .map(|d| format!("{}:{}: {}", d.line, d.column, d.message))
        .collect()
}

#[test]
fn single_tokens_have_the_expected_kind() {
    // Arrange
    let cases = [
        ("hello", TokenKind::Identifier),
        ("_foo_1", TokenKind::Identifier),
        ("123", TokenKind::Integer),
        ("0xab6", TokenKind::Integer),
        ("01234567", TokenKind::Integer),
        ("1.", TokenKind::Float),
        (".5", TokenKind::Float),
        ("1e-10", TokenKind::Float),
        ("1.5E+7", TokenKind::Float),
        ("'hello'", TokenKind::String),
        ("\"a\\\"b\"", TokenKind::String),
        ("+", TokenKind::Symbol),
        (".", TokenKind::Symbol),
    ];

    for (source, kind) in cases {
        // Act
        let tokens = tokens(source);

        // Assert
        let end = source.len() as i32;
        assert_eq!(tokens, [(kind, source.to_string(), 0, 0, end)]);
        assert_eq!(errors(source), Vec::<String>::new());
    }
}

#[test]
fn tabs_advance_to_a_multiple_of_eight() {
    // Arrange
    let source = "foo\tbar\n\t x";

    // Act
    let tokens = tokens(source);

    // Assert
    let positions: Vec<_> = tokens.iter().map(|t| (t.2, t.3, t.4)).collect();
    assert_eq!(positions, [(0, 0, 3), (0, 8, 11), (1, 9, 10)]);
}

#[test]
fn errors_carry_position_and_text() {
    // Arrange
    let cases = [
        ("'\\l'", "0:2: Invalid escape sequence in string literal."),
        ("'\\x'", "0:3: Expected hex digits for escape sequence."),
        ("'foo", "0:4: Unexpected end of string."),
        (
            "'bar\nfoo",
            "0:4: Multiline strings are not allowed. Did you miss a \"?.",
        ),
        (
            "'\\u01' foo",
            "0:5: Expected four hex digits for \\u escape sequence.",
        ),
        ("123foo", "0:3: Need space between number and identifier."),
        ("0x foo", "0:2: \"0x\" must be followed by hex digits."),
        (
            "0541823",
            "0:4: Numbers starting with leading zero must be in octal.",
        ),
        ("1e foo", "0:2: \"e\" must be followed by exponent."),
        (
            "1.2.3",
            "0:3: Already saw decimal point or exponent; can't have another one.",
        ),
        ("0x1.2", "0:3: Hex and octal numbers must be integers."),
        (
            "a.1",
            "0:1: Need space between identifier and decimal point.",
        ),
        (
            "\u{8}",
            "0:0: Invalid control characters encountered in text.",
        ),
        ("\u{c0}", "0:0: Interpreting non ascii codepoint 195."),
    ];

    for (source, expected) in cases {
        // Act
        let errors = errors(source);

        // Assert
        assert_eq!(errors[0], expected, "source: {source:?}");
    }
}

#[test]
fn unterminated_block_comment_names_its_start() {
    // Arrange
    let source = "a /* foo";

    // Act
    let errors = errors(source);

    // Assert
    assert_eq!(
        errors,
        [
            "0:8: End-of-file inside block comment.",
            "0:2:   Comment started here.",
        ]
    );
}

/// Comments between the tokens `prev` and `next`.
fn comments(source: &str) -> (String, Vec<String>, String) {
    let mut tokenizer = Tokenizer::new(source.as_bytes());
    tokenizer.advance();
    let comments = tokenizer.next_with_comments();
    (
        comments.previous_trailing,
        comments.detached,
        comments.next_leading,
    )
}

#[test]
fn comments_attach_to_the_nearest_declaration() {
    // Arrange
    let detached = |texts: &[&str]| texts.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    let cases = [
        ("prev next", "", detached(&[]), ""),
        ("prev /* ignored */ next", "", detached(&[" ignored "]), ""),
        ("prev // trailing\nnext", " trailing\n", detached(&[]), ""),
        (
            "prev\n// leading\n// more\nnext",
            "",
            detached(&[]),
            " leading\n more\n",
        ),
        (
            "prev\n// trailing\n\n// leading\nnext",
            " trailing\n",
            detached(&[]),
            " leading\n",
        ),
        (
            "prev\n\n// detached\n\n// leading\nnext",
            "",
            detached(&[" detached\n"]),
            " leading\n",
        ),
        ("prev /* trailing */\nnext", " trailing ", detached(&[]), ""),
        (
            "prev\n/* leading\n * line\n */\nnext",
            "",
            detached(&[]),
            " leading\n line\n",
        ),
        ("prev\n// a\n}", " a\n", detached(&[]), ""),
    ];

    for (source, trailing, detached, leading) in cases {
        // Act
        let result = comments(source);

        // Assert
        let expected = (trailing.to_string(), detached, leading.to_string());
        assert_eq!(result, expected, "source: {source:?}");
    }
}

#[test]
fn integers_are_limited_by_the_maximum() {
    // Arrange
    let cases = [
        ("0", u64::MAX, Some(0)),
        ("0123", u64::MAX, Some(0o123)),
        ("0xabCD", u64::MAX, Some(0xabcd)),
        ("18446744073709551615", u64::MAX, Some(u64::MAX)),
        ("18446744073709551616", u64::MAX, None),
        ("0x10000000000000000", u64::MAX, None),
        ("089", u64::MAX, None),
        ("127", 127, Some(127)),
        ("128", 127, None),
    ];

    for (text, max, expected) in cases {
        // Act
        let value = parse_integer(text.as_bytes(), max);

        // Assert
        assert_eq!(value, expected, "text: {text}");
    }
}

#[test]
fn floats_accept_unfinished_and_suffixed_forms() {
    // Arrange
    let cases = [
        ("1.", 1.0),
        (".25", 0.25),
        ("1e", 1.0),
        ("1e+", 1.0),
        ("5f", 5.0),
        ("1.5F", 1.5),
        ("1e9999999", f64::INFINITY),
    ];

    for (text, expected) in cases {
        // Act
        let value = parse_float(text.as_bytes());

        // Assert
        assert_eq!(value, expected, "text: {text}");
    }
}

#[test]
fn string_escapes_are_decoded_to_bytes() {
    // Arrange
    let cases: &[(&str, &[u8])] = &[
        ("'hello'", b"hello"),
        ("\"blah\\nblah2\"", b"blah\nblah2"),
        (
            "'\\1x\\1\\123\\739\\52\\334n\\3'",
            b"\x01x\x01\x53\x3b9\x2a\xdcn\x03",
        ),
        ("'\\x20\\x4'", b"\x20\x04"),
        ("\"\\a\\b\\v\\f\"", b"\x07\x08\x0b\x0c"),
        (
            "'\\u0024\\u00a2\\u20ac\\U00024b62'",
            "$\u{a2}\u{20ac}\u{24b62}".as_bytes(),
        ),
        // A surrogate pair, and halves of one.
        ("'\\ud852\\udf62'", "\u{24b62}".as_bytes()),
        ("'\\ud852XX'", b"\xed\xa1\x92XX"),
        // Broken input must not panic.
        ("'\\", b"\\"),
        ("'", b""),
        ("'\\x", b"\x00"),
        ("'\\u1", b"u1"),
    ];

    for (token, expected) in cases {
        // Act
        let value = parse_string(token.as_bytes());

        // Assert
        assert_eq!(value, *expected, "token: {token}");
    }
}
