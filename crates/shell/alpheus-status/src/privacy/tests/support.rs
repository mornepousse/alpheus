//! What the privacy tests share: graph nodes and links, a capture, an indicator.

use alpheus_sources::sound::pipewire::capture::capture;
use alpheus_sources::sound::pipewire::graph_link::GraphLink;
use alpheus_sources::sound::pipewire::graph_node::GraphNode;
use alpheus_vocab::privacy::capture::Capture;
use alpheus_vocab::privacy::indicator::Indicator;
use std::time::Duration;

/// A node of this class that is running.
pub(super) fn running_node(class: &str) -> GraphNode {
    GraphNode { class: class.into(), running: true, ..GraphNode::default() }
}

/// A running node of this class that belongs to the app `name`.
pub(super) fn app_node(class: &str, name: &str) -> GraphNode {
    GraphNode { app: Some(name.into()), ..running_node(class) }
}

/// A link from the node `output` to the node `input`.
pub(super) fn graph_link(output: u32, input: u32, active: bool) -> GraphLink {
    GraphLink { output, input, active }
}

/// What the rules find in a graph of these nodes (by id) and links.
pub(super) fn capture_of(nodes: Vec<(u32, GraphNode)>, links: Vec<GraphLink>) -> Capture {
    let nodes = nodes.into_iter().collect();
    let links = links.into_iter().enumerate().map(|(i, l)| (i as u32 + 100, l)).collect();
    capture(&nodes, &links)
}

/// An indicator held by these apps, and by an unnamed holder when `unnamed`.
pub(super) fn indicator(names: &[&str], unnamed: bool) -> Indicator {
    Indicator { names: names.iter().map(|s| s.to_string()).collect(), unnamed }
}

/// A capture in which only the microphone is held, by these apps.
pub(super) fn mic_held_by(names: &[&str]) -> Capture {
    Capture { mic: indicator(names, false), ..Capture::default() }
}

/// `n` milliseconds.
pub(super) fn millis(n: u64) -> Duration {
    Duration::from_millis(n)
}
