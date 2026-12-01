use kvlog::key::MAX_KEY_LEN;
use kvlog::put::{check_put, PutError};
use kvlog::recover::MAX_RECORD;

#[test]
fn put_limits_table() {
    let long_key = "k".repeat(MAX_KEY_LEN + 1);
    let max_key = "k".repeat(MAX_KEY_LEN);
    // 'é' is 2 bytes in UTF-8: this key is over the limit in bytes but under it in chars.
    let wide_key = "é".repeat(MAX_KEY_LEN / 2 + 1);
    let cases: Vec<(&str, &str, usize, Result<(), PutError>)> = vec![
        ("ok", "a", 1, Ok(())),
        ("empty key", "", 1, Err(PutError::EmptyKey)),
        ("key at the limit", &max_key, 0, Ok(())),
        (
            "key one over",
            &long_key,
            0,
            Err(PutError::KeyTooLong {
                len: MAX_KEY_LEN + 1,
            }),
        ),
        (
            "newline",
            "ab\ncd",
            1,
            Err(PutError::NewlineInKey { at: 2 }),
        ),
        (
            "multibyte key over in bytes",
            &wide_key,
            0,
            Err(PutError::KeyTooLong {
                len: MAX_KEY_LEN + 2,
            }),
        ),
        (
            "newline offset is in bytes",
            "é\n",
            1,
            Err(PutError::NewlineInKey { at: 2 }),
        ),
        ("record at the limit", "a", MAX_RECORD - 1, Ok(())),
        (
            "record one over",
            "a",
            MAX_RECORD,
            Err(PutError::RecordTooLarge {
                len: MAX_RECORD + 1,
            }),
        ),
        // First violation wins: a long key is reported before its oversized value.
        (
            "order",
            &long_key,
            MAX_RECORD,
            Err(PutError::KeyTooLong {
                len: MAX_KEY_LEN + 1,
            }),
        ),
    ];
    for (name, key, val_len, want) in cases {
        assert_eq!(check_put(key, &vec![0u8; val_len]), want, "case {name:?}");
    }
}

#[test]
fn errors_explain_themselves() {
    let e: Box<dyn std::error::Error> = Box::new(check_put("a\n", b"").unwrap_err());
    assert_eq!(e.to_string(), "key has a newline at byte 1");
}
