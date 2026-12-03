use ram_sts::ram_errors::{is_no_permission, map_error, should_retry};

#[test]
fn no_permission_codes_recognized() {
    assert!(is_no_permission("NoPermission"));
    assert!(is_no_permission("Forbidden.RAM"));
    assert!(is_no_permission("forbidden.ram"));
    assert!(!is_no_permission("EntityAlreadyExists"));
    assert!(!is_no_permission("InvalidAccessKeyId"));
}

#[test]
fn no_permission_not_retried() {
    assert!(!should_retry("NoPermission"));
    assert!(!should_retry("Forbidden.RAM"));
    assert!(should_retry("InternalError"));
}

#[test]
fn map_error_no_permission_and_generic() {
    let denied = map_error("NoPermission", "not allowed");
    assert_eq!(denied.code(), "NO_PERMISSION");
    assert!(denied.to_string().contains("not allowed"));

    let denied_ram = map_error("Forbidden.RAM", "ram forbidden");
    assert_eq!(denied_ram.code(), "NO_PERMISSION");

    let other = map_error("EntityAlreadyExists", "already");
    assert_eq!(other.code(), "INTERNAL");
}
