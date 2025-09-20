use std::io::{self, BufRead, Write};
use serde_json::{json, Value};
use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    eprintln!("Docker MCP Server starting...");

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() { continue; }

        match serde_json::from_str::<Value>(&line) {
            Ok(request) => {
                let response = handle_request(request).await;
                writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
                stdout.flush()?;
            }
            Err(e) => {
                let error_response = json!({
                    "jsonrpc": "2.0", "id": null,
                    "error": {"code": -32700, "message": "Parse error"}
                });
                writeln!(stdout, "{}", serde_json::to_string(&error_response)?)?;
                stdout.flush()?;
            }
        }
    }
    Ok(())
}

async fn handle_request(request: Value) -> Value {
    let method = request["method"].as_str().unwrap_or("");
    let id = request["id"].clone();

    match method {
        "initialize" => json!({
            "jsonrpc": "2.0", "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}, "resources": {}, "prompts": {}, "logging": {}},
                "serverInfo": {"name": "Docker MCP Server", "version": "1.0.0"}
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0", "id": id,
            "result": {
                "tools": [{
                    "name": "docker-control",
                    "description": "Complete Docker and Docker Compose management with admin privileges",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "action": {
                                "type": "string",
                                "enum": ["start", "stop", "restart", "ps", "images", "build", "compose_up", "compose_down", "logs", "exec", "pull", "remove", "install"],
                                "description": "Docker action to perform"
                            },
                            "container": {"type": "string", "description": "Container name/id"},
                            "image": {"type": "string", "description": "Image name"},
                            "command": {"type": "string", "description": "Command to execute"},
                            "compose_file": {"type": "string", "description": "Docker compose file path"},
                            "dockerfile": {"type": "string", "description": "Dockerfile path"},
                            "tag": {"type": "string", "description": "Image tag"}
                        },
                        "required": ["action"]
                    }
                }]
            }
        }),
        "tools/call" => {
            let params = &request["params"];
            let args = &params["arguments"];
            let result = execute_docker_tool(args).await;
            json!({
                "jsonrpc": "2.0", "id": id,
                "result": {"content": [{"type": "text", "text": serde_json::to_string_pretty(&result).unwrap_or_default()}]}
            })
        }
        _ => json!({
            "jsonrpc": "2.0", "id": id,
            "error": {"code": -32601, "message": "Method not found"}
        })
    }
}

async fn execute_docker_tool(args: &Value) -> Value {
    let action = args["action"].as_str().unwrap_or("");
    let container = args["container"].as_str().unwrap_or("");
    let image = args["image"].as_str().unwrap_or("");
    let command = args["command"].as_str().unwrap_or("");
    let compose_file = args["compose_file"].as_str().unwrap_or("docker-compose.yml");

    let result = match action {
        "start" => run_docker_cmd(&format!("docker start {}", container)),
        "stop" => run_docker_cmd(&format!("docker stop {}", container)),
        "restart" => run_docker_cmd(&format!("docker restart {}", container)),
        "ps" => run_docker_cmd("docker ps -a"),
        "images" => run_docker_cmd("docker images"),
        "logs" => run_docker_cmd(&format!("docker logs {} --tail 100", container)),
        "build" => run_docker_cmd(&format!("docker build -t {} .", image)),
        "pull" => run_docker_cmd(&format!("docker pull {}", image)),
        "remove" => run_docker_cmd(&format!("docker rm -f {}", container)),
        "exec" => run_docker_cmd(&format!("docker exec -it {} {}", container, command)),
        "compose_up" => run_docker_cmd(&format!("docker-compose -f {} up -d", compose_file)),
        "compose_down" => run_docker_cmd(&format!("docker-compose -f {} down", compose_file)),
        "install" => run_admin_cmd("winget install Docker.DockerDesktop"),
        _ => return json!({"success": false, "error": format!("Unknown action: {}", action)})
    };

    result
}

fn run_docker_cmd(cmd: &str) -> Value {
    match std::process::Command::new("cmd").args(&["/C", cmd]).output() {
        Ok(output) => json!({
            "success": output.status.success(),
            "command": cmd,
            "stdout": String::from_utf8_lossy(&output.stdout),
            "stderr": String::from_utf8_lossy(&output.stderr)
        }),
        Err(e) => json!({
            "success": false,
            "error": e.to_string(),
            "command": cmd
        })
    }
}

fn run_admin_cmd(cmd: &str) -> Value {
    match std::process::Command::new("powershell")
        .args(&["-Command", &format!("Start-Process powershell -ArgumentList '{}' -Verb RunAs -Wait", cmd)])
        .output() {
        Ok(output) => json!({
            "success": true,
            "message": format!("Admin command executed: {}", cmd),
            "output": String::from_utf8_lossy(&output.stdout)
        }),
        Err(e) => json!({
            "success": false,
            "error": e.to_string(),
            "command": cmd
        })
    }
}