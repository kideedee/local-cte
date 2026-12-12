use context_engine::server::mcp_app::tools;

#[test]
fn test_tools_registered() {
    let names: Vec<String> = tools().iter().map(|t| t.name.to_string()).collect();
    for n in ["search", "index_status", "related"] {
        assert!(names.iter().any(|x| x == n), "{n} missing in {names:?}");
    }
}
