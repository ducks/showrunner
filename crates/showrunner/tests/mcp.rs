#![cfg(feature = "mcp")]
mod common;
use common::Temp;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
};

struct Client {
    app: Child,
    reader: BufReader<ChildStdout>,
    seq: u32,
    modern: bool,
}
impl Client {
    fn start(t: &Temp, modern: bool, ro: bool) -> Self {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_showrunner"));
        cmd.args(["mcp", "serve", "--project"]).arg(&t.0);
        if ro {
            cmd.arg("--read-only");
        }
        let mut app = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let reader = BufReader::new(app.stdout.take().unwrap());
        let mut c = Self {
            app,
            reader,
            seq: 0,
            modern,
        };
        let info = if modern {
            c.rpc("server/discover", json!({}))
        } else {
            let v=c.rpc("initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"room-test","version":"1"}}));
            assert_eq!(v["result"]["protocolVersion"], "2025-11-25");
            assert_eq!(v["result"]["serverInfo"]["name"], "showrunner");
            writeln!(
                c.app.stdin.as_mut().unwrap(),
                "{}",
                json!({"jsonrpc":"2.0","method":"notifications/initialized"})
            )
            .unwrap();
            v
        };
        for cap in ["tools", "prompts", "resources"] {
            assert!(info["result"]["capabilities"][cap].is_object(), "{info}")
        }
        c
    }
    fn rpc(&mut self, m: &str, mut p: Value) -> Value {
        self.seq += 1;
        if self.modern {
            p["_meta"] = json!({"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"room-test","version":"1"},"io.modelcontextprotocol/clientCapabilities":{}});
        }
        writeln!(
            self.app.stdin.as_mut().unwrap(),
            "{}",
            json!({"jsonrpc":"2.0","id":self.seq,"method":m,"params":p})
        )
        .unwrap();
        let mut s = String::new();
        self.reader.read_line(&mut s).unwrap();
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["id"], self.seq, "{s}");
        v
    }
    fn tool(&mut self, name: &str, args: Value) -> Value {
        let v = self.rpc("tools/call", json!({"name":name,"arguments":args}));
        assert!(
            v["result"]["structuredContent"].is_object() && v["result"]["isError"] != true,
            "{v}"
        );
        v["result"]["structuredContent"].clone()
    }
    fn denied(&mut self, name: &str, args: Value) {
        let v = self.rpc("tools/call", json!({"name":name,"arguments":args}));
        assert!(
            v["error"].is_object() || v["result"]["isError"] == true,
            "{v}"
        )
    }
    fn close(mut self) {
        drop(self.app.stdin.take());
        assert!(self.app.wait().unwrap().success());
        assert_eq!(self.reader.lines().count(), 0)
    }
}
#[test]
fn discover_and_read() {
    let t = Temp::sample();
    let mut c = Client::start(&t, true, true);
    let catalog = c.rpc("tools/list", json!({}));
    let tools = catalog["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 13);
    assert!(
        tools
            .iter()
            .all(|t| t["annotations"]["readOnlyHint"] == true)
    );
    assert_eq!(
        c.rpc("resources/list", json!({}))["result"]["resources"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        c.rpc("resources/templates/list", json!({}))["result"]["resourceTemplates"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    assert_eq!(
        c.rpc("prompts/list", json!({}))["result"]["prompts"]
            .as_array()
            .unwrap()
            .len(),
        15
    );
    assert!(
        c.rpc("prompts/get", json!({"name":"write_scene"}))
            .to_string()
            .contains("Fountain")
    );
    assert!(
        c.rpc(
            "resources/read",
            json!({"uri":"showrunner://screenplay/counter"})
        )
        .to_string()
        .contains("timer")
    );
    assert!(
        c.rpc(
            "resources/read",
            json!({"uri":"showrunner://production/../manifest"})
        )["error"]
            .is_object()
    );
    assert_eq!(c.tool("project_status", json!({}))["counts"]["beat"], 12);
    c.denied("entity_put", json!({"entity":{"id":"bad","kind":"item"}}));
    c.denied("entity_get", json!({}));
    c.denied("entity_get", json!({"id":"absent"}));
    assert!(!t.0.join("development/bad.toml").exists());
    c.close()
}
#[test]
fn edit_capture_and_reproduce() {
    let t = Temp::sample();
    let mut c = Client::start(&t, false, false);
    let tools = c.rpc("tools/list", json!({}));
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 19);
    let old = c.tool("proposal_preview", json!({"id":"quiet"}));
    let new=c.tool("entity_put",json!({"entity":{"kind":"note","id":"second","target":"counter","status":"open","details":{"observation":"Pause?"}}}));
    c.denied(
        "proposal_apply",
        json!({"id":"quiet","revision":old["revision"]}),
    );
    c.denied(
        "entity_put",
        json!({"entity":{"id":"../out","kind":"item"}}),
    );
    c.denied("production_capture", json!({"id":"../outside"}));
    c.tool(
        "proposal_apply",
        json!({"id":"quiet","revision":new["revision"]}),
    );
    assert_eq!(
        c.tool("entity_get", json!({"id":"quiet"}))["entity"]["status"],
        "accepted"
    );
    assert_eq!(
        c.tool("production_capture", json!({"id":"first"}))["success"],
        true
    );
    assert_eq!(
        c.tool("production_verify", json!({"id":"first"}))["manifest"]["errors"],
        0
    );
    assert_eq!(
        c.tool("narrative_trace", json!({"id":"first","limit":1}))["next"],
        1
    );
    assert_eq!(
        c.tool("narrative_state", json!({"id":"first","scene":"counter"}))["people"]["guest"]["location"],
        "kitchen"
    );
    assert_eq!(
        c.tool(
            "production_reproduce",
            json!({"left":"first","right":"repeat"})
        )["artifacts_match"],
        true
    );
    c.tool("production_diff", json!({"left":"first","right":"repeat"}));
    c.close()
}

#[test]
fn explicit_root_and_discovery_only() {
    let out = Command::new(env!("CARGO_BIN_EXE_showrunner"))
        .args(["mcp", "serve"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let t = Temp::sample();
    Client::start(&t, true, true).close();
}
