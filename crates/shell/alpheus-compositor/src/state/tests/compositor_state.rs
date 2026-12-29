use crate::state::example::example;

#[test]
fn workspaces_by_output_and_unknown_output() {
    let e = example();
    let names = |s: &str| e.workspaces_of(s).iter().map(|w| w.name.as_str()).collect::<Vec<_>>();
    assert_eq!(names("HDMI-A-1"), ["2", "4", "5"]);
    assert_eq!(names("DVI-I-1"), ["3", "web"]);
    assert_eq!(names(""), ["1", "2", "4", "5", "3", "web"]);
    assert_eq!(names("HEADLESS-1"), ["1", "2", "4", "5", "3", "web"]);
}

#[test]
fn focused_output_follows_the_focused_workspace() {
    let mut e = example();
    assert_eq!(e.focused_output(), Some("HDMI-A-1"));
    for w in &mut e.workspaces {
        w.focused = false;
    }
    assert_eq!(e.focused_output(), None, "no focused workspace: the compositor picks");
    e.workspaces[4].focused = true;
    assert_eq!(e.focused_output(), Some("DVI-I-1"));
}
