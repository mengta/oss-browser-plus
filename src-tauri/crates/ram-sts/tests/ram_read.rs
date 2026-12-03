use httpmock::prelude::*;
use oss::http::{HttpClient, HttpConfig};
use ram_sts::ram_read::{
    get_policy, get_user, list_access_keys, list_groups, list_policies_for_user, list_roles,
    list_users, list_users_page,
};
use ram_sts::sts::StsCredentials;
use serde_json::json;

fn creds() -> StsCredentials {
    StsCredentials {
        access_key_id: "LTAI-FIXTURE".to_string(),
        access_key_secret: "secret".to_string(),
        security_token: None,
    }
}

fn client() -> HttpClient {
    HttpClient::new(HttpConfig {
        retry_times: 0,
        ..HttpConfig::default()
    })
    .unwrap()
}

#[tokio::test]
async fn read_methods_hit_actions_and_parse() {
    let server = MockServer::start();
    let endpoint = format!("http://{}", server.address());
    let ep = Some(endpoint.as_str());

    let users = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "ListUsers");
        then.status(200)
            .body(json!({"Users":{"User":[{"UserName":"alice"}]}}).to_string());
    });
    let groups = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "ListGroups");
        then.status(200)
            .body(json!({"Groups":{"Group":[]}}).to_string());
    });
    let roles = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "ListRoles");
        then.status(200)
            .body(json!({"Roles":{"Role":[{"RoleName":"r1"}]}}).to_string());
    });
    let pol = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "ListPoliciesForUser");
        then.status(200)
            .body(json!({"Policies":{"Policy":[{"PolicyName":"p1"}]}}).to_string());
    });
    let user = server.mock(|when, then| {
        when.method(GET).path("/").query_param("Action", "GetUser");
        then.status(200)
            .body(json!({"User":{"UserName":"alice"}}).to_string());
    });
    let policy = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "GetPolicy");
        then.status(200)
            .body(json!({"Policy":{"PolicyName":"p1"}}).to_string());
    });
    let keys = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "ListAccessKeys");
        then.status(200)
            .body(json!({"AccessKeys":{"AccessKey":[]}}).to_string());
    });

    let c = client();
    let cr = creds();
    assert_eq!(
        list_users(&c, &cr, ep).await.unwrap()["Users"]["User"][0]["UserName"],
        "alice"
    );
    assert!(list_groups(&c, &cr, ep).await.unwrap()["Groups"]["Group"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        list_roles(&c, &cr, ep).await.unwrap()["Roles"]["Role"][0]["RoleName"],
        "r1"
    );
    assert_eq!(
        list_policies_for_user(&c, &cr, "alice", ep).await.unwrap()["Policies"]["Policy"][0]
            ["PolicyName"],
        "p1"
    );
    assert_eq!(
        get_user(&c, &cr, "alice", ep).await.unwrap()["User"]["UserName"],
        "alice"
    );
    assert_eq!(
        get_policy(&c, &cr, "p1", "Custom", ep).await.unwrap()["Policy"]["PolicyName"],
        "p1"
    );
    assert!(
        list_access_keys(&c, &cr, "alice", ep).await.unwrap()["AccessKeys"]["AccessKey"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    assert_eq!(users.hits(), 1);
    assert_eq!(groups.hits(), 1);
    assert_eq!(roles.hits(), 1);
    assert_eq!(pol.hits(), 1);
    assert_eq!(user.hits(), 1);
    assert_eq!(policy.hits(), 1);
    assert_eq!(keys.hits(), 1);
}

#[tokio::test]
async fn list_users_page_passes_marker_and_max() {
    let server = MockServer::start();
    let endpoint = format!("http://{}", server.address());
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "ListUsers")
            .query_param("Marker", "M2")
            .query_param("MaxItems", "50");
        then.status(200)
            .body(json!({"Users":{"User":[]},"IsTruncated":true}).to_string());
    });
    let value = list_users_page(
        &client(),
        &creds(),
        Some("M2"),
        Some(50),
        Some(endpoint.as_str()),
    )
    .await
    .unwrap();
    assert_eq!(value["IsTruncated"], json!(true));
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn no_permission_maps_to_no_permission() {
    let server = MockServer::start();
    let endpoint = format!("http://{}", server.address());
    server.mock(|when, then| {
        when.method(GET).path("/").query_param("Action", "GetUser");
        then.status(403)
            .body(json!({"Code":"NoPermission","Message":"forbidden"}).to_string());
    });
    let error = get_user(&client(), &creds(), "alice", Some(endpoint.as_str()))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "NO_PERMISSION");
}
