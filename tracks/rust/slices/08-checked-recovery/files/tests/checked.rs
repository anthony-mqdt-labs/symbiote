use kvlog::checked::{crc32, frame, open, CRC_LEN};
use kvlog::record::{Record, HEADER_LEN};
use kvlog::recover::MAX_RECORD;

fn framed(k: &str, v: &str) -> Vec<u8> {
    frame(&Record {
        key: k.to_string(),
        value: v.as_bytes().to_vec(),
    })
}

fn log_of(entries: &[(&str, &str)]) -> Vec<u8> {
    entries.iter().flat_map(|(k, v)| framed(k, v)).collect()
}

#[test]
fn crc32_matches_the_standard_check_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
}

#[test]
fn clean_log_rebuilds_the_index() {
    let log = log_of(&[("a", "1"), ("b", "2"), ("a", "3"), ("b", "")]);
    let o = open(&log);
    assert_eq!(o.index.get("a"), Some(&b"3"[..]));
    assert_eq!(o.index.get("b"), None);
    assert_eq!((o.valid_len, o.corrupt), (log.len(), false));
}

#[test]
fn short_last_frame_is_a_torn_write() {
    let good = log_of(&[("a", "1")]);
    let mut log = good.clone();
    log.extend(&framed("a", "2")[..7]);
    let o = open(&log);
    assert_eq!(o.index.get("a"), Some(&b"1"[..]));
    assert_eq!((o.valid_len, o.corrupt), (good.len(), false));
}

#[test]
fn damaged_last_frame_is_a_torn_write() {
    let good = log_of(&[("a", "1")]);
    let mut log = good.clone();
    log.extend(framed("a", "2"));
    *log.last_mut().unwrap() ^= 0x01;
    let o = open(&log);
    assert_eq!(
        o.index.get("a"),
        Some(&b"1"[..]),
        "a flipped bit must not become a value"
    );
    assert_eq!((o.valid_len, o.corrupt), (good.len(), false));
}

#[test]
fn damage_before_the_end_is_corruption() {
    let good = log_of(&[("a", "1")]);
    let mut log = good.clone();
    log.extend(framed("b", "2"));
    log.extend(framed("c", "3"));
    log[good.len() + CRC_LEN + HEADER_LEN + 1] ^= 0x01; // b's value byte
    let o = open(&log);
    assert_eq!(o.index.get("b"), None);
    assert_eq!(o.index.get("c"), None, "nothing after damage is trusted");
    assert_eq!((o.valid_len, o.corrupt), (good.len(), true));
}

#[test]
fn impossible_length_is_corruption() {
    let good = log_of(&[("a", "1")]);
    let mut log = good.clone();
    log.extend(0u32.to_le_bytes()); // crc
    log.extend(1u32.to_le_bytes()); // key_len
    log.extend(((MAX_RECORD as u32) * 4).to_le_bytes()); // val_len
    log.extend(b"k0123456789");
    let o = open(&log);
    assert_eq!(o.index.len(), 1);
    assert_eq!((o.valid_len, o.corrupt), (good.len(), true));
}
