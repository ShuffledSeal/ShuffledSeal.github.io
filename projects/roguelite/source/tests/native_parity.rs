use roguelite_next_run::evaluation::{parity_fixture, stable_json};

#[test]
fn checked_native_wasm_parity_fixture_matches_native_engine() {
    let expected = include_str!("fixtures/native-wasm-parity.json");
    let actual = stable_json(&parity_fixture()).unwrap();
    assert_eq!(
        actual, expected,
        "run cargo run --example evaluation -- --write"
    );
}
