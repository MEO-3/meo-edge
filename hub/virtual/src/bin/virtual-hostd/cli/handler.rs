use super::node;
use crate::service::NodeService;

/// Runs a command and returns the text to print.
pub fn handle(nodes: &mut NodeService, line: &str) -> String {
    let (command, argument) = line.split_once(' ').unwrap_or((line, ""));
    let argument = argument.trim();
    let result = match command {
        "health" => Ok("ok\n".into()),
        "create" => node::create(nodes, argument),
        "list" => node::list(nodes),
        "start" => node::start(nodes, argument),
        "stop" => node::stop(nodes, argument),
        "delete" => node::delete(nodes, argument),
        _ => Err("unknown command".into()),
    };
    result.unwrap_or_else(|e| format!("error: {e}\n"))
}
