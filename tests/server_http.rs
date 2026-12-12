//! Integration: the real `context-engine serve` binary on a free port with a temp home and a fixture git repo, called
//! with rmcp's client; tool list and error texts compared with tests/fixtures/tools.json (dumped from the Python server).
mod common;
use common::{commit_all, repo};
use context_engine::config;
use context_engine::server::mcp_app::tools;
use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::{Value, json};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/tools.json")).unwrap()
}

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill(); // the child this test started
        let _ = self.0.wait();
    }
}

/// property names, required list, per-property default and description
fn shape(schema: &Value) -> Value {
    let props = schema["properties"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let mut required: Vec<_> = schema["required"].as_array().cloned().unwrap_or_default();
    required.sort_by_key(|v| v.to_string());
    let per: serde_json::Map<String, Value> = props
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                json!({"default": v.get("default"), "description": v.get("description")}),
            )
        })
        .collect();
    json!({"properties": per, "required": required})
}

fn same_as_python(listed: &[Value]) {
    let fx = fixture();
    let py = fx["tools"].as_array().unwrap();
    let mut got: Vec<&str> = listed.iter().map(|t| t["name"].as_str().unwrap()).collect();
    got.sort();
    assert_eq!(got, ["index_status", "related", "search"]);
    for p in py {
        let r = listed.iter().find(|t| t["name"] == p["name"]).unwrap();
        assert_eq!(r["description"], p["description"], "{}", p["name"]);
        assert_eq!(
            shape(&r["inputSchema"]),
            shape(&p["inputSchema"]),
            "{}",
            p["name"]
        );
    }
}

#[test]
fn tool_list_matches_python_schemas() {
    let fx = fixture();
    assert_eq!(fx["name"], config::SERVER_NAME);
    assert_eq!(fx["instructions"], config::SERVER_INSTRUCTIONS);
    same_as_python(
        &tools()
            .iter()
            .map(|t| serde_json::to_value(t).unwrap())
            .collect::<Vec<_>>(),
    );
}

fn text(r: &CallToolResult) -> String {
    serde_json::to_value(&r.content[0]).unwrap()["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn daemon_serves_the_three_tools() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(
        tmp.path(),
        "r",
        &[(
            "RefundService.java",
            "class RefundService {\n  // refund handling, ünïcode\n  void refund() {}\n}\n".into(),
        )],
    );
    commit_all(&r);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let port = std::net::TcpListener::bind((config::HOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    std::fs::write(home.join("config.toml"), format!("port = {port}\n")).unwrap();
    config::add_repo_at(&home.join("config.toml"), r.to_str().unwrap(), Some("r")).unwrap();
    let _d = Daemon(
        Command::new(env!("CARGO_BIN_EXE_context-engine"))
            .arg("serve")
            .env("CONTEXT_ENGINE_HOME", &home)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let url = format!("http://{}:{port}/mcp", config::HOST);
    let client = {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let t = StreamableHttpClientTransport::from_config(
                StreamableHttpClientTransportConfig::with_uri(url.clone()),
            );
            match ().serve(t).await {
                Ok(c) => break c,
                Err(e) if Instant::now() > end => panic!("daemon not reachable: {e}"),
                Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
            }
        }
    };
    let call = |name: &'static str, a: Value| {
        let c = &client;
        async move {
            let mut p = CallToolRequestParams::new(name);
            if let Value::Object(o) = a {
                p = p.with_arguments(o);
            }
            c.call_tool(p).await.unwrap()
        }
    };

    // Tool list
    let listed: Vec<Value> = client
        .list_all_tools()
        .await
        .unwrap()
        .iter()
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    same_as_python(&listed);

    // the indexer thread has indexed the fixture repo
    let end = Instant::now() + Duration::from_secs(30);
    let st = loop {
        let v = call("index_status", json!({}))
            .await
            .structured_content
            .unwrap();
        if v["repos"][0]["chunks"].as_i64().unwrap_or(0) > 0 && v["indexing"] == false {
            break v;
        }
        assert!(Instant::now() < end, "not indexed: {v}");
        tokio::time::sleep(Duration::from_millis(300)).await;
    };
    assert_eq!(st["repos"][0]["repo"], "r");
    assert_eq!(st["hint"], "run `context-engine download-models`"); // no embedder yet

    // search: structuredContent and the same object as pretty JSON text
    let res = call("search", json!({"query": "refund"})).await;
    let v = res.structured_content.clone().unwrap();
    assert_eq!(v["results"][0]["path"], "RefundService.java");
    assert_eq!(v["status"]["semantic"], "unavailable");
    assert_eq!(text(&res), serde_json::to_string_pretty(&v).unwrap());
    assert!(text(&res).contains("ünïcode") || text(&res).contains("refund"));

    // Validation errors: Python's ToolError texts
    for (tool, args, msg) in fixture()["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e[0].as_str().unwrap(), e[1].clone(), e[2].as_str().unwrap()))
    {
        if msg.contains("known:") {
            continue; // depends on the registered repos
        }
        let tool: &'static str = if tool == "search" {
            "search"
        } else {
            "related"
        };
        let res = call(tool, args).await;
        assert_eq!(res.is_error, Some(true));
        assert_eq!(text(&res), msg);
    }
    let res = call("search", json!({"query": "a", "repos": ["zz"]})).await;
    assert_eq!(
        text(&res),
        "Error executing tool search: unknown repo: zz; known: r"
    );
    let res = call(
        "related",
        json!({"repo": "r", "symbol": "a", "route": "/x"}),
    )
    .await;
    assert_eq!(
        (res.is_error, text(&res).as_str()),
        (
            Some(true),
            "Error executing tool related: give exactly one of symbol or route"
        )
    );
    let res = call("related", json!({"repo": "r"})).await;
    assert_eq!(
        text(&res),
        "Error executing tool related: give exactly one of symbol or route"
    );
    let res = call(
        "related",
        json!({"repo": "r", "symbol": "RefundService.refund"}),
    )
    .await;
    let v = res.structured_content.unwrap();
    assert_eq!(
        (&v["found"], &v["definitions"][0]["line"]),
        (&json!(true), &json!(3))
    );
    let res = call("related", json!({"repo": "r", "symbol": "Nope"})).await;
    assert_eq!(res.structured_content.unwrap()["found"], false);
    let res = call(
        "related",
        json!({"repo": "r", "route": "GET /refunds/{id}"}),
    )
    .await;
    assert_eq!(res.structured_content.unwrap()["route"], "/refunds/{}");

    // Budget: k = 50 never exceeds RESPONSE_CHARS
    let res = call("search", json!({"query": "refund", "k": 50})).await;
    assert!(text(&res).chars().count() <= config::RESPONSE_CHARS);
    client.cancel().await.unwrap();
}
