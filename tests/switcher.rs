use gio::{Entry, switcher::*};
#[test]
fn finds_fifty_tabs_sleeping_titles_urls_bookmarks_and_history() {
    let choices = (0..50)
        .map(|i| {
            Choice::new(
                &format!("Tài liệu {i}"),
                &format!("https://github.com/demo/{i}"),
                Target::Tab(i),
                i == 49,
            )
        })
        .collect();
    let entry = |title: &str| Entry {
        title: title.into(),
        url: format!("https://{title}.test/"),
        ts: 1,
    };
    let mut q = Switcher::new(choices, &[entry("Bookmark")], &[entry("History")]);
    q.step(-1);
    assert_eq!(q.selected, 51);
    q.step(1);
    assert_eq!(q.selected, 0);
    q.search("TÀI  github  49");
    assert!(q.get(0).unwrap().sleeping);
    assert_eq!(q.get(0).unwrap().target, Target::Tab(49));
    assert!(q.get(1).is_none());
    q.search("bookmark.test");
    assert!(matches!(q.get(0).unwrap().target, Target::Bookmark(_)));
    q.search("history");
    assert!(matches!(q.get(0).unwrap().target, Target::History(_)));
    q.search("notfound");
    q.step(-1);
    assert!(q.get(q.selected).is_none());
    assert!(!gio::scene::quick(&q, true).is_empty());
}
