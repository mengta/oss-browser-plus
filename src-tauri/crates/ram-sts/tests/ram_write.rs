use httpmock::prelude::*;
use oss::http::{HttpClient, HttpConfig};
use ram_sts::ram_write::{
    attach_policy_to_group, attach_policy_to_role, attach_policy_to_user, create_access_key,
    create_policy, create_user, delete_access_key, delete_user, detach_policy_from_user,
    update_access_key, update_user,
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
async fn write_methods_hit_correct_actions() {
    let server = MockServer::start();
    let endpoint = format!("http://{}", server.address());
    let ep = Some(endpoint.as_str());

    let actions = [
        "CreateUser",
        "UpdateUser",
        "DeleteUser",
        "CreateAccessKey",
        "UpdateAccessKey",
        "DeleteAccessKey",
        "AttachPolicyToUser",
        "AttachPolicyToRole",
        "AttachPolicyToGroup",
        "DetachPolicyFromUser",
        "CreatePolicy",
    ];
    let mut mocks = Vec::new();
    for action in actions {
        mocks.push(server.mock(|when, then| {
            when.method(GET).path("/").query_param("Action", action);
            then.status(200)
                .body(json!({"RequestId":"req-1","Action":action}).to_string());
        }));
    }

    let c = client();
    let cr = creds();
    create_user(&c, &cr, "alice", Some("Alice"), ep)
        .await
        .unwrap();
    update_user(&c, &cr, "alice", Some("bob"), None, ep)
        .await
        .unwrap();
    delete_user(&c, &cr, "bob", ep).await.unwrap();
    create_access_key(&c, &cr, "bob", ep).await.unwrap();
    update_access_key(&c, &cr, "bob", "AK1", "Active", ep)
        .await
        .unwrap();
    delete_access_key(&c, &cr, "bob", "AK1", ep).await.unwrap();
    attach_policy_to_user(&c, &cr, "bob", "P1", "Custom", ep)
        .await
        .unwrap();
    attach_policy_to_role(&c, &cr, "role1", "P1", "Custom", ep)
        .await
        .unwrap();
    attach_policy_to_group(&c, &cr, "g1", "P1", "Custom", ep)
        .await
        .unwrap();
    detach_policy_from_user(&c, &cr, "bob", "P1", "Custom", ep)
        .await
        .unwrap();
    create_policy(&c, &cr, "P2", "{}", Some("desc"), ep)
        .await
        .unwrap();

    for (index, mock) in mocks.iter().enumerate() {
        assert_eq!(mock.hits(), 1, "action {} 未命中", actions[index]);
    }
}

#[tokio::test]
async fn create_policy_passes_document_param() {
    let server = MockServer::start();
    let endpoint = format!("http://{}", server.address());
    let mock = server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "CreatePolicy")
            .query_param("PolicyName", "P2")
            .query_param("PolicyDocument", "{\"x\":1}");
        then.status(200).body(json!({"RequestId":"r"}).to_string());
    });
    create_policy(
        &client(),
        &creds(),
        "P2",
        "{\"x\":1}",
        None,
        Some(endpoint.as_str()),
    )
    .await
    .unwrap();
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn idempotent_error_maps_internal() {
    let server = MockServer::start();
    let endpoint = format!("http://{}", server.address());
    server.mock(|when, then| {
        when.method(GET)
            .path("/")
            .query_param("Action", "CreateUser");
        then.status(409)
            .body(json!({"Code":"EntityAlreadyExists","Message":"exists"}).to_string());
    });
    let error = create_user(&client(), &creds(), "alice", None, Some(endpoint.as_str()))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "INTERNAL");
    assert!(error.to_string().contains("EntityAlreadyExists"));
}
