//! `SLATE_EMBEDDER=fake` swaps in the fake embedder only in a build with
//! the `fake-embedder` feature (the app's tests turn it on); any other
//! build, a release among them, ignores it.

#[cfg(not(feature = "fake-embedder"))]
#[test]
fn without_the_test_feature_slate_embedder_fake_is_ignored() {
    // SAFETY: this test binary runs this one test.
    unsafe { std::env::set_var("SLATE_EMBEDDER", "fake") };
    assert!(!slate_core::embedding::fake_from_env());
}

#[cfg(feature = "fake-embedder")]
#[test]
fn with_the_test_feature_slate_embedder_fake_asks_for_the_fake() {
    // SAFETY: this test binary runs this one test.
    unsafe { std::env::set_var("SLATE_EMBEDDER", "fake") };
    assert!(slate_core::embedding::fake_from_env());
}
