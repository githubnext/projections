use super::{Notice, english_of, entries_of, recorded, set_on};
use serde_json::{Value, json};

/// `notice`'s English and its words, as a comparison records them.
fn said(notice: &Notice) -> (String, Value) {
    let entry = notice.entry();
    assert_eq!(entry["message"], notice.english());
    (notice.english().to_owned(), entry["words"].clone())
}

#[test]
fn a_notice_says_its_side_as_a_closed_set_and_its_projection_as_code() {
    let (english, words) = said(&super::other_revision_changes_code("head", "api", vec!["src/a.ts".to_owned()]));
    assert_eq!(
        english,
        "The base revision changes the component code of projection `api` (declared sources: `src/a.ts`). This comparison uses the head revision's definition; compare with `--definition base` to use the base revision's version, which runs the base revision's projection code"
    );
    assert_eq!(
        words,
        json!([{"id": "cli.other-revision-changes-code", "args": {"side": "head", "projection": "api", "sources": ["src/a.ts"]}}])
    );
}

#[test]
fn a_failed_install_quotes_what_it_said_and_its_logs_on_their_own_lines() {
    let notice = super::own_packages_not_installed(
        vec!["0123456789ab".to_owned(), "ba9876543210".to_owned()],
        "Prepare step node-install (yarn install) failed: exited with exit status: 1",
        vec!["➤ YN0028: no".to_owned(), "➤ YN0000: done".to_owned()],
        vec!["/tmp/a.log".to_owned()],
    );
    assert_eq!(
        notice.english(),
        "Installing the own Node packages of commits `0123456789ab`, `ba9876543210` failed, so the working tree's were borrowed (approximate). Prepare step node-install (yarn install) failed: exited with exit status: 1:\n  ➤ YN0028: no\n  ➤ YN0000: done\n  Its log: /tmp/a.log"
    );
    let quiet = super::own_packages_not_installed(vec!["0123456789ab".to_owned()], "Install failed", Vec::new(), Vec::new());
    assert_eq!(
        quiet.english(),
        "Installing the own Node packages of commit `0123456789ab` failed, so the working tree's were borrowed (approximate). Install failed:"
    );
}

#[test]
fn a_limitation_a_comparison_repeats_keeps_its_words() {
    let limitation = crate::limitation::unwritable_paths(&["a:b".to_owned()], 10);
    let notice = Notice::from(&limitation);
    assert_eq!(notice.entry(), limitation.entry());
}

#[test]
fn notices_are_recorded_as_english_and_as_entries_in_order_and_read_back() {
    let notices = [
        super::undefined_at_both("api"),
        Notice::plain("The before extraction was saved before …"),
    ];
    let (english, entries) = recorded(&notices);
    assert_eq!(english, json!([notices[0].english(), notices[1].english()]));
    assert_eq!(entries[1], json!({"message": notices[1].english()}));
    let mut item = json!({"id": "api"});
    set_on(&mut item, &notices);
    assert_eq!(entries_of(&item), notices);
    // A document saved before entries is read from its English alone.
    let older = json!({"notices": english});
    assert_eq!(entries_of(&older), [Notice::plain(notices[0].english()), notices[1].clone()]);
    assert_eq!(english_of(&older), english_of(&item));
    set_on(&mut item, &[]);
    assert_eq!(item, json!({"id": "api"}));
}
