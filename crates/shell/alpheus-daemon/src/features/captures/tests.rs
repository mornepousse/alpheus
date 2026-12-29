//! The tests of the capture flow that read the glue: the flow's own are with the model.

/// The ignored verb's notice is really sent: `capture_begin` hands the flow's answer to the
/// notifications when it refuses a capture. Reading the source is what pins the wiring, as the
/// notification server is not reachable from a unit test.
#[test]
fn a_refused_capture_sends_the_flows_ignored_notice() {
    let source = include_str!("app/flow.rs");
    let start = source.find("    pub(crate) fn capture_begin(").expect("capture_begin");
    let body = &source[start..start + source[start..].find("\n    }\n").expect("its end")];
    let refused = body.find("self.capture.flow.begin(job)").expect("the flow refuses");
    let asked = body.find("if let Some(n) = self.capture.flow.ignored_notice()").expect("the notice is asked for");
    let sent = body.find("self.capture_notify(n)").expect("and sent");
    assert!(refused < asked && asked < sent, "{body}");
    assert!(body[refused..asked].contains("return;") || body[asked..].contains("return;"), "a refused capture still ends there: {body}");
}

/// The protocol's eight transforms land on the frame's own eight, one to one: a swapped pair would
/// turn a capture of a rotated screen the wrong way.
#[test]
fn each_output_transform_is_the_frame_s_transform_of_the_same_name() {
    use crate::features::captures::screencopy::transform::transform_of;
    use alpheus_captures::pixels::transform::Transform;
    use smithay_client_toolkit::reexports::client::protocol::wl_output::Transform as Wl;
    let pairs = [
        (Wl::Normal, Transform::Normal),
        (Wl::_90, Transform::_90),
        (Wl::_180, Transform::_180),
        (Wl::_270, Transform::_270),
        (Wl::Flipped, Transform::Flipped),
        (Wl::Flipped90, Transform::Flipped90),
        (Wl::Flipped180, Transform::Flipped180),
        (Wl::Flipped270, Transform::Flipped270),
    ];
    for (wl, own) in pairs {
        assert_eq!(transform_of(wl), own, "{wl:?}");
    }
}
