use kvlog::snapshot::Store;

#[test]
fn checkpoint_truncates_the_log_and_keeps_state() {
    let mut s = Store::new();
    s.put("a", b"1");
    s.put("a", b"2");
    s.put("b", b"3");
    let before = s.live().unwrap();
    s.checkpoint().unwrap();
    assert!(s.log.is_empty());
    assert_eq!(s.live().unwrap(), before);
}

#[test]
fn second_checkpoint_keeps_keys_from_the_first() {
    let mut s = Store::new();
    s.put("a", b"1");
    s.checkpoint().unwrap();
    s.put("b", b"2");
    s.checkpoint().unwrap();
    assert_eq!(s.get("a").unwrap(), Some(b"1".to_vec()), "a was lost");
    assert_eq!(s.get("b").unwrap(), Some(b"2".to_vec()));
}

#[test]
fn delete_after_checkpoint_stays_deleted() {
    let mut s = Store::new();
    s.put("a", b"1");
    s.checkpoint().unwrap();
    s.delete("a");
    s.checkpoint().unwrap();
    assert_eq!(
        s.get("a").unwrap(),
        None,
        "a came back from the old snapshot"
    );
}

#[test]
fn snapshot_holds_one_record_per_live_key() {
    let mut s = Store::new();
    for i in 0..100u8 {
        s.put("hot", &[i + 1]);
        if i % 10 == 0 {
            s.checkpoint().unwrap();
        }
    }
    s.put("cold", b"x");
    s.checkpoint().unwrap();
    let restarted = Store {
        snapshot: s.snapshot.clone(),
        log: Vec::new(),
    };
    let live = restarted.live().unwrap();
    assert_eq!(live.len(), 2);
    assert_eq!(restarted.get("hot").unwrap(), Some(vec![100]));
    assert_eq!(s.snapshot.len(), (8 + 3 + 1) + (8 + 4 + 1));
}
