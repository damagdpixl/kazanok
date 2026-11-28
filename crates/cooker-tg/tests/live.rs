//! Live smoke test against the real Bot API. Registers nothing (no setMyCommands).
//!
//! ```sh
//! COOKER_BOT_TOKEN=... cargo test -- --ignored --nocapture
//! ```

#[tokio::test]
#[ignore = "hits the real Telegram API"]
async fn get_me_returns_the_cooker_bot() {
    let token = std::env::var("COOKER_BOT_TOKEN").expect("set COOKER_BOT_TOKEN");
    let client = cooker_tg::TgClient::new(token, None);
    let me = client.get_me().await.expect("getMe failed");
    println!("getMe: {me}");
    assert_eq!(me["is_bot"], true);
    assert_eq!(me["username"], "Cooker_sdfglkjhsdgkhjfl_bot");
}
