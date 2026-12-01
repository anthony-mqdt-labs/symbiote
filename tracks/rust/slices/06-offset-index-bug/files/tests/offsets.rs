use kvlog::offsets::{build_offsets, read_at};
use kvlog::record::Record;

fn log_of(entries: &[(&str, &str)]) -> Vec<u8> {
    entries
        .iter()
        .flat_map(|(k, v)| {
            Record {
                key: k.to_string(),
                value: v.as_bytes().to_vec(),
            }
            .encode()
        })
        .collect()
}

#[test]
fn first_record_lives_at_offset_zero() {
    let log = log_of(&[("a", "1")]);
    let offsets = build_offsets(&log).unwrap();
    assert_eq!(offsets.get("a"), Some(&0));
}

#[test]
fn every_offset_decodes_to_its_own_key() {
    let log = log_of(&[("a", "1"), ("bb", "22"), ("a", "333"), ("ccc", "4")]);
    let offsets = build_offsets(&log).unwrap();
    assert_eq!(offsets.len(), 3);
    for (key, &at) in &offsets {
        let got = Record::decode(log.get(at..).unwrap_or(&[])).map(|(r, _)| r.key);
        assert_eq!(
            got.as_ref(),
            Ok(key),
            "offset {at} for {key:?} is not that key's record"
        );
    }
}

#[test]
fn reads_see_the_newest_value() {
    let log = log_of(&[("a", "1"), ("b", "2"), ("a", "3")]);
    let offsets = build_offsets(&log).unwrap();
    assert_eq!(read_at(&log, &offsets, "a"), Some(b"3".to_vec()));
    assert_eq!(read_at(&log, &offsets, "b"), Some(b"2".to_vec()));
    assert_eq!(read_at(&log, &offsets, "zz"), None);
}

#[test]
fn tombstone_hides_the_key() {
    let log = log_of(&[("a", "1"), ("a", "")]);
    let offsets = build_offsets(&log).unwrap();
    assert_eq!(read_at(&log, &offsets, "a"), None);
}
