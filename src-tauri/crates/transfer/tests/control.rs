use transfer::control::{is_canceled, CancelToken};

#[test]
fn cancel_token_flags_and_reports() {
    let token = CancelToken::new();
    assert!(!token.is_cancelled());
    assert!(token.check().is_ok());
    token.cancel();
    assert!(token.is_cancelled());
    let error = token.check().unwrap_err();
    assert!(is_canceled(&error));
}

#[test]
fn cancel_token_clone_shares_flag() {
    let token = CancelToken::new();
    let clone = token.clone();
    clone.cancel();
    assert!(token.is_cancelled(), "克隆应共享同一标志");
}
