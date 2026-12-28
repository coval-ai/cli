use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{json, Value};
use tempfile::TempDir;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "fixture-key-should-never-appear";

fn command(home: &TempDir) -> Command {
    #[allow(deprecated)]
    let mut cmd = Command::cargo_bin("coval").unwrap();
    cmd.env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .env("COVAL_NO_UPDATE_CHECK", "1")
        .env_remove("COVAL_API_KEY")
        .env_remove("COVAL_API_URL")
        .env_remove("COVAL_WORKSPACE_ID");
    cmd
}

fn output(cmd: &mut Command, expected_exit: i32) -> Value {
    let result = cmd
        .assert()
        .code(expected_exit)
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains(KEY).not());
    serde_json::from_slice(&result.get_output().stdout).unwrap()
}

async fn api(response: ResponseTemplate, expected: u64) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/agents"))
        .and(header("X-API-Key", KEY))
        .and(header("X-Coval-Workspace-Id", "fixture"))
        .and(query_param("page_size", "1"))
        .respond_with(response)
        .expect(expected)
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn whoami_only_reports_configuration() {
    let home = tempfile::tempdir().unwrap();
    let server = MockServer::start().await;
    let value = output(
        command(&home)
            .env("COVAL_API_KEY", KEY)
            .env("COVAL_API_URL", server.uri())
            .args(["--agent", "whoami"]),
        0,
    );
    assert_eq!(value["data"]["configured"], true);
    assert_eq!(value["data"].get("authenticated"), Some(&Value::Null));
    assert_eq!(value["data"]["api_key"], "fixt...pear");
    assert!(server.received_requests().await.unwrap().is_empty());
    command(&home)
        .env("COVAL_API_KEY", KEY)
        .arg("whoami")
        .assert()
        .success()
        .stdout(predicate::str::contains("not verified"))
        .stdout(predicate::str::contains(KEY).not());
    let empty = output(
        command(&home)
            .env("COVAL_API_KEY", " ")
            .args(["--agent", "whoami"]),
        0,
    );
    assert_eq!(empty["data"]["configured"], false);
    assert_eq!(empty["data"]["authenticated"], false);
    assert_eq!(empty["data"]["api_key"], Value::Null);
}

#[test]
fn help_does_not_echo_credentials() {
    let home = tempfile::tempdir().unwrap();
    for args in [
        &["--help"][..],
        &["agent", "doctor", "--help"],
        &["--agent", "runs", "list", "--help"],
        &["login", "--help"],
        &["--api-key", KEY, "whoami", "--help"],
        &["login", "--api-key", KEY, "--help"],
    ] {
        command(&home)
            .env("COVAL_API_KEY", KEY)
            .env(
                "COVAL_API_URL",
                format!("https://example.invalid/?token={KEY}"),
            )
            .args(args)
            .assert()
            .success()
            .stderr(predicate::str::is_empty())
            .stdout(predicate::str::contains(KEY).not());
    }
}

#[tokio::test]
async fn diagnosis_distinguishes_rejection_scope_and_unavailable_api() {
    let home = tempfile::tempdir().unwrap();
    let config_dir = home.path().join(".config/coval");
    std::fs::create_dir_all(&config_dir).unwrap();
    let config_path = config_dir.join("config.toml");
    let saved = "api_key = \"previous\"\nworkspace_id = \"fixture\"\n";
    std::fs::write(&config_path, saved).unwrap();

    for (response, exit, code, authenticated) in [
        (
            ResponseTemplate::new(401).set_body_string(KEY),
            2,
            "unauthenticated",
            json!(false),
        ),
        (
            ResponseTemplate::new(403).set_body_json(json!({
                "error": {"code":"PERMISSION_DENIED", "message":KEY,
                    "details":[{"field":"permissions","description":KEY}]}
            })),
            2,
            "permission_denied",
            Value::Null,
        ),
        (
            ResponseTemplate::new(403).set_body_json(json!({
                "error": {"code":"PERMISSION_DENIED", "message":KEY,
                    "details":[{"field":"X-API-Key","description":KEY}]}
            })),
            2,
            "request_blocked",
            Value::Null,
        ),
        (
            ResponseTemplate::new(403).set_body_string("<html>Forbidden</html>"),
            2,
            "request_blocked",
            Value::Null,
        ),
        (
            ResponseTemplate::new(503)
                .set_body_json(json!({"error": {"code":"UNAUTHENTICATED", "message":KEY}})),
            1,
            "server_error",
            Value::Null,
        ),
        (
            ResponseTemplate::new(200).set_body_string(KEY),
            1,
            "server_error",
            Value::Null,
        ),
    ] {
        let server = api(response, 2).await;
        let doctor = output(
            command(&home)
                .env("COVAL_API_URL", server.uri())
                .env("COVAL_API_KEY", KEY)
                .args(["--agent", "agent", "doctor"]),
            0,
        );
        assert_eq!(doctor["ok"], true);
        assert_eq!(doctor["data"]["auth"]["configured"], true);
        assert_eq!(doctor["data"]["auth"]["authenticated"], authenticated);
        assert_eq!(doctor["data"]["api"]["connectivity"]["ok"], false);
        assert_eq!(doctor["warnings"][0]["code"], code);

        let login = output(
            command(&home).env("COVAL_API_URL", server.uri()).args([
                "--agent",
                "login",
                "--api-key",
                KEY,
            ]),
            exit,
        );
        assert_eq!(login["ok"], false);
        assert_eq!(login["error"]["code"], code);
        for result in [&login["error"], &doctor["warnings"][0]] {
            assert_eq!(
                result["message"].as_str().unwrap().contains("agents:read"),
                code == "permission_denied"
            );
        }
        assert_eq!(std::fs::read_to_string(&config_path).unwrap(), saved);
    }
}

#[tokio::test]
async fn login_verifies_the_selected_workspace_and_saves_the_key_with_its_origin() {
    let home = tempfile::tempdir().unwrap();
    let server = api(
        ResponseTemplate::new(200).set_body_json(json!({"agents":[]})),
        1,
    )
    .await;
    let login = output(
        command(&home).args([
            "--agent",
            "--workspace",
            "fixture",
            "--api-url",
            &format!("{}/v1/", server.uri()),
            "login",
            "--api-key",
            KEY,
        ]),
        0,
    );
    assert_eq!(login["data"]["authenticated"], true);
    let config = std::fs::read_to_string(home.path().join(".config/coval/config.toml")).unwrap();
    let saved: toml::Value = toml::from_str(&config).unwrap();
    assert_eq!(saved["api_key"].as_str(), Some(KEY));
    assert_eq!(saved["api_url"].as_str(), Some(server.uri().as_str()));
    assert!(saved.get("workspace_id").is_none());
}

#[tokio::test]
async fn probe_does_not_follow_redirects_or_echo_url_credentials() {
    let home = tempfile::tempdir().unwrap();
    let other = MockServer::start().await;
    let server = api(
        ResponseTemplate::new(302).insert_header("Location", other.uri().as_str()),
        1,
    )
    .await;
    for (url, code, checked) in [
        (server.uri(), "server_error", true),
        (
            format!("{}?secret={KEY}", other.uri()),
            "validation_error",
            false,
        ),
        (format!("invalid-{KEY}"), "validation_error", false),
        (
            format!("{}/other/{KEY}", other.uri()),
            "validation_error",
            false,
        ),
    ] {
        let value = output(
            command(&home)
                .env("COVAL_API_URL", url)
                .env("COVAL_API_KEY", KEY)
                .env("COVAL_WORKSPACE_ID", "fixture")
                .args(["--agent", "agent", "doctor"]),
            0,
        );
        assert_eq!(value["warnings"][0]["code"], code);
        assert_eq!(
            value["data"]["auth"].get("authenticated"),
            Some(&Value::Null)
        );
        assert_eq!(value["data"]["api"]["connectivity"]["checked"], checked);
    }
    assert!(other.received_requests().await.unwrap().is_empty());
}

#[test]
fn connection_failure_keeps_authentication_unknown() {
    let home = tempfile::tempdir().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let value = output(
        command(&home)
            .env("COVAL_API_URL", &url)
            .env("COVAL_API_KEY", KEY)
            .args(["--agent", "agent", "doctor"]),
        0,
    );
    assert_eq!(value["warnings"][0]["code"], "network_error");
    assert_eq!(
        value["data"]["auth"].get("authenticated"),
        Some(&Value::Null)
    );
    let login = output(
        command(&home)
            .env("COVAL_API_URL", &url)
            .args(["--agent", "login", "--api-key", KEY]),
        5,
    );
    assert_eq!(login["error"]["code"], "network_error");
    assert!(!home.path().join(".config/coval/config.toml").exists());
}

#[tokio::test]
async fn login_preserves_unreadable_configuration_without_sending_the_key() {
    let home = tempfile::tempdir().unwrap();
    let config_dir = home.path().join(".config/coval");
    std::fs::create_dir_all(&config_dir).unwrap();
    let config_path = config_dir.join("config.toml");
    let malformed = format!("api_key = \"{KEY}");
    std::fs::write(&config_path, &malformed).unwrap();
    let server = MockServer::start().await;
    let login = output(
        command(&home).env("COVAL_API_URL", server.uri()).args([
            "--agent",
            "login",
            "--api-key",
            KEY,
        ]),
        1,
    );
    assert_eq!(login["error"]["code"], "cli_error");
    assert!(server.received_requests().await.unwrap().is_empty());
    assert_eq!(std::fs::read_to_string(config_path).unwrap(), malformed);
}
