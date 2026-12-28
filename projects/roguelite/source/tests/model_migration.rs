use roguelite_next_run::model::{Filters, Preferences};

#[test]
fn v5_filter_urls_and_saved_preferences_migrate_without_new_keys() {
    let filters: Filters =
        serde_json::from_str(r#"{"q":"","mood":"all","play":"all","sort":"match","cap":10.0}"#)
            .unwrap();
    assert_eq!(filters.curiosity, "balanced");
    assert!(filters.reference.is_empty());
    assert!(filters.avoid.is_empty());

    let preferences: Preferences = serde_json::from_str(
        r#"{"shortlist":["game-a"],"dismissed":["game-b"],"completed":["game-c"]}"#,
    )
    .unwrap();
    assert_eq!(preferences.shortlist.len(), 1);
    assert_eq!(preferences.dismissed.len(), 1);
    assert_eq!(preferences.completed.len(), 1);
}

#[test]
fn session_fields_are_sanitised_but_not_written_into_preferences() {
    let parsed: Filters = serde_json::from_str(
        r#"{"curiosity":"unbounded","reference":"  game-a  ","avoid":"game-b"}"#,
    )
    .unwrap();
    let filters = parsed.sanitised();
    assert_eq!(filters.curiosity, "balanced");
    assert_eq!(filters.reference, "game-a");
    assert_eq!(filters.avoid, "game-b");
    let preferences = Preferences::default();
    assert!(preferences.shortlist.is_empty());
    assert!(preferences.dismissed.is_empty());
    assert!(preferences.completed.is_empty());
}
