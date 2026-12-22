//! The two kinds of object the capture graph keeps: a node and a link.

/// A node as the privacy rules need it. `class` is the raw `media.class`; the parser has already
/// worked out `camera_device` (a v4l2 or libcamera device, or the Camera role) and the app name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraphNode {
    pub class: String,
    pub running: bool,
    /// `stream.monitor`.
    pub monitor: bool,
    /// `stream.capture.sink`.
    pub capture_sink: bool,
    /// A member of a `node.link-group`.
    pub link_group: bool,
    /// `node.passive`.
    pub passive: bool,
    pub camera_device: bool,
    pub app: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphLink {
    pub output: u32,
    pub input: u32,
    pub active: bool,
}
