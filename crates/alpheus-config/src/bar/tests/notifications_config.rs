//! What a whole `bar.toml` gives for `notifications_config.rs`.

use super::support::file;
use crate::bar::bar_config::BarConfig;
use crate::bar::module_id::ModuleId;
use crate::notify::notifications_config::NotificationsConfig;
use crate::notify::notify_rule::NotifyRule;
use crate::notify::rule_action::RuleAction;
use crate::notify::rule_urgency::RuleUrgency;

#[test]
fn notifications_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!(
        d.notifications,
        NotificationsConfig {
            timeout: 5,
            timeout_min: 2,
            timeout_max: 20,
            max_visible: 4,
            width: 40,
            history: 50,
            dnd_while_sharing: false,
            rules: Vec::new()
        }
    );
    assert!(d.modules.contains(&ModuleId::Notifications), "on by default");
    assert_eq!(BarConfig::from_text("height = 22").unwrap().notifications, NotificationsConfig::default(), "absent: defaults");
    let c = BarConfig::from_text("[notifications]\ntimeout = 8\ntimeout_max = 30\nmax_visible = 2\nwidth = 60\nhistory = 0\n").unwrap();
    assert_eq!(
        c.notifications,
        NotificationsConfig {
            timeout: 8,
            timeout_min: 2,
            timeout_max: 30,
            max_visible: 2,
            width: 60,
            history: 0,
            dnd_while_sharing: false,
            rules: Vec::new()
        }
    );
    for t in [
        "[notifications]\ntimeout_min = 1\ntimeout = 1\ntimeout_max = 1",
        "[notifications]\ntimeout_max = 600",
        "[notifications]\nmax_visible = 1",
        "[notifications]\nmax_visible = 8",
        "[notifications]\nwidth = 24",
        "[notifications]\nwidth = 80",
        "[notifications]\nhistory = 200",
    ] {
        assert!(BarConfig::from_text(t).is_ok(), "{t}: bounds included");
    }
}

#[test]
fn notifications_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    let order = "notifications: need 1 ≤ timeout_min ≤ timeout ≤ timeout_max ≤ 600 s";
    for (t, got) in [
        ("[notifications]\ntimeout_min = 0", "(got 0, 5, 20)"),
        ("[notifications]\ntimeout = 1", "(got 2, 1, 20)"),
        ("[notifications]\ntimeout = 30", "(got 2, 30, 20)"),
        ("[notifications]\ntimeout_max = 601", "(got 2, 5, 601)"),
    ] {
        let e = err(t);
        assert!(e.contains(order) && e.contains(got), "{t}: {e}");
    }
    for (t, want) in [
        ("[notifications]\nmax_visible = 0", "notifications.max_visible 0 out of range 1 to 8"),
        ("[notifications]\nmax_visible = 9", "notifications.max_visible 9"),
        ("[notifications]\nwidth = 23", "notifications.width 23 out of range 24 to 80 cells"),
        ("[notifications]\nwidth = 81", "notifications.width 81"),
        ("[notifications]\nhistory = 201", "notifications.history 201 out of range 0 to 200"),
    ] {
        let e = err(t);
        assert!(e.contains(want), "{t}: {e}");
    }
    assert!(BarConfig::from_text("[notifications]\nhistory = -1").is_err(), "not a u16");
    assert!(BarConfig::from_text("[notifications]\nmax_visible = 256").is_err(), "not a u8");
    assert!(err("[notifications]\nsound = true").contains("sound"), "unknown key refused");
    let (c, w) = BarConfig::load(&file("notifications", "[notifications]\nwidth = 5\n"));
    assert_eq!(c, BarConfig::default(), "defaults, as for any invalid bar.toml");
    assert!(w.is_some_and(|w| w.contains("bar.toml invalid") && w.contains("notifications.width")));
}

#[test]
fn dnd_while_sharing_defaults_off_and_reads_true() {
    assert!(!BarConfig::default().notifications.dnd_while_sharing);
    let c = BarConfig::from_text("[notifications]\ndnd_while_sharing = true\n").unwrap();
    assert!(c.notifications.dnd_while_sharing);
    assert_eq!(c.notifications.history, 50, "the rest stays default");
}

#[test]
fn the_notification_rules_parse_with_their_bounds() {
    let c = BarConfig::from_text(
        "[[notifications.rules]]\napp = \"Chatty\"\naction = \"mute\"\n\
         [[notifications.rules]]\napp = \"Pager\"\nurgency = \"critical\"\n\
         [[notifications.rules]]\napp = \"Slow\"\naction = \"mute\"\nurgency = \"low\"\n",
    )
    .unwrap();
    let rule = |app: &str, action, urgency| NotifyRule { app: app.into(), action, urgency };
    assert_eq!(
        c.notifications.rules,
        vec![
            rule("Chatty", Some(RuleAction::Mute), None),
            rule("Pager", None, Some(RuleUrgency::Critical)),
            rule("Slow", Some(RuleAction::Mute), Some(RuleUrgency::Low)),
        ]
    );
    assert!(BarConfig::default().notifications.rules.is_empty());
}

#[test]
fn notification_rules_are_validated() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[[notifications.rules]]\napp = \"\"\naction = \"mute\"\n").contains("notifications.rules[1]: app empty"));
    assert!(
        err("[[notifications.rules]]\napp = \"A\"\naction = \"mute\"\n[[notifications.rules]]\napp = \"B\"\n")
            .contains("notifications.rules[2]: needs action or urgency")
    );
    assert!(
        err("[[notifications.rules]]\napp = \"A\"\naction = \"drop\"\nurgency = \"low\"\n")
            .contains("notifications.rules[1]: drop takes no urgency")
    );
    assert!(BarConfig::from_text("[[notifications.rules]]\napp = \"A\"\naction = \"silence\"\n").is_err());
    assert!(BarConfig::from_text("[[notifications.rules]]\nname = \"A\"\naction = \"mute\"\n").is_err());
    let many = |n: usize| "[[notifications.rules]]\napp = \"A\"\naction = \"mute\"\n".repeat(n);
    assert_eq!(BarConfig::from_text(&many(32)).unwrap().notifications.rules.len(), 32);
    assert!(err(&many(33)).contains("notifications.rules: at most 32 (got 33)"));
}

#[test]
fn notification_rule_apps_are_trimmed_and_bounded() {
    let rule = |app: &str| format!("[[notifications.rules]]\napp = \"{app}\"\naction = \"mute\"\n");
    assert_eq!(BarConfig::from_text(&rule("  Chatty ")).unwrap().notifications.rules[0].app, "Chatty");
    assert!(BarConfig::from_text(&rule("   ")).unwrap_err().contains("rules[1]: app empty"));
    assert!(BarConfig::from_text(&rule(&"a".repeat(64))).is_ok());
    assert!(BarConfig::from_text(&rule(&"a".repeat(65))).unwrap_err().contains("rules[1]: app too long"));
    assert!(BarConfig::from_text(&rule("a\\u0007b")).unwrap_err().contains("control characters"));
}
