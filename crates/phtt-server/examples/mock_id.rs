//! Runs the mock ID provider for local end-to-end work. Start `phtt-server` with
//! `ID_ISSUER` set to the printed issuer, then `curl "$ISSUER/mint?sub=ada&name=Ada"` for an
//! id_token to send to `POST /api/pair`.

#[path = "../tests/common/mock_id.rs"]
mod mock_id;

#[tokio::main]
async fn main() {
    let addr = std::env::var("MOCK_ID_BIND").unwrap_or_else(|_| "127.0.0.1:8788".into());
    let mock = mock_id::MockId::start(addr.parse().expect("MOCK_ID_BIND must be host:port")).await;
    println!("mock ID issuer: {}", mock.issuer);
    let _ = tokio::signal::ctrl_c().await;
}
