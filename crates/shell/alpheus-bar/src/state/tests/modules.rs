use super::super::modules::needs::NeedsOf as _;
use super::super::modules::row::ModuleRow as _;
use super::super::modules::table::MODULES;
use crate::layout::grid::group_kind::GroupKind;
use crate::layout::grid::hue::Hue;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_config::bar::needs::Needs;
use alpheus_vocab::popup::module_popup::ModulePopup;

/// Every variant with the row it must have. The `match` is exhaustive: a variant added to
/// `ModuleId` stops this file compiling until it is listed here, and listed, its row must exist.
macro_rules! rows {
    ($($variant:ident => $index:expr),* $(,)?) => {
        #[expect(dead_code, reason = "never called: its match makes a new `ModuleId` fail to compile")]
        fn row_of(m: ModuleId) -> usize {
            match m {
                $(ModuleId::$variant => $index),*
            }
        }
        const LISTED: &[(ModuleId, usize)] = &[$((ModuleId::$variant, $index)),*];
    };
}

rows! {
    Launcher => 0, Workspaces => 1, Window => 2, Keyboard => 3, Media => 4, Privacy => 5, Shield => 6, Failed => 7,
    Volume => 8, Network => 9, Vpn => 10, Bluetooth => 11, Battery => 12, Peripherals => 13, Resources => 14,
    Tray => 15, Notifications => 16, Osd => 17, Quick => 18, Displays => 19, Custom => 20, Timer => 21, Clock => 22,
    Power => 23,
}

/// The table is indexed by `ModuleId as usize`: one row per variant, in variant order.
#[test]
fn one_row_per_module_in_variant_order() {
    for &(m, i) in LISTED {
        assert_eq!(m as usize, i, "{m:?}'s discriminant is not its row");
        assert_eq!(MODULES.get(i).map(|r| r.id), Some(m), "{m:?} has no row at {i}");
    }
    assert_eq!(LISTED.len(), MODULES.len(), "a row for no variant, or a variant for no row");
    for (i, spec) in MODULES.iter().enumerate() {
        assert_eq!(spec.id as usize, i, "{} is not at its own index", spec.name);
    }
}

#[test]
fn names_are_unique_and_lowercase() {
    for (i, a) in MODULES.iter().enumerate() {
        assert_eq!(a.name, a.name.to_lowercase());
        assert!(MODULES[i + 1..].iter().all(|b| b.name != a.name), "{} twice", a.name);
    }
}

/// The modules that never draw a cell, and the popups' owners.
#[test]
fn segments_and_popups_belong_to_the_right_modules() {
    let no_segment: Vec<ModuleId> = MODULES.iter().filter(|m| m.segment.is_none()).map(|m| m.id).collect();
    assert_eq!(no_segment, [ModuleId::Osd, ModuleId::Displays]);
    let gated: Vec<ModuleId> = MODULES.iter().filter(|m| m.popup_needs_quick).map(|m| m.id).collect();
    let [shield, volume, network, vpn] = [ModuleId::Shield, ModuleId::Volume, ModuleId::Network, ModuleId::Vpn];
    let [bluetooth, battery, peripherals] = [ModuleId::Bluetooth, ModuleId::Battery, ModuleId::Peripherals];
    assert_eq!(gated, [shield, volume, network, vpn, bluetooth, battery, peripherals]);
    assert!(MODULES.iter().filter(|m| m.popup_needs_quick).all(|m| m.popup == Some(ModulePopup::Quick)));
    assert_eq!(ModuleId::Notifications.spec().group, GroupKind::Status, "the bell joins the status block");
}

/// The two modules split from network and battery read what their parent reads and open the quick
/// panel: they work without the parent in the list.
#[test]
fn the_split_modules_read_their_parent_s_source() {
    for (id, needs, tab, hue) in
        [(ModuleId::Vpn, Needs::NETWORK, None, None), (ModuleId::Peripherals, Needs::BATTERY, Some("power"), Some(Hue::Green))]
    {
        let spec = id.spec();
        assert_eq!(Needs::of(&[id]), needs, "{id:?}");
        assert_eq!((spec.popup, spec.tab, spec.hue, spec.group), (Some(ModulePopup::Quick), tab, hue, GroupKind::Status), "{id:?}");
        assert!(spec.tooltip.is_some() && spec.segment.is_some(), "{id:?}");
    }
}

/// The failed-units module reads the Units domain, opens the Diag tab, draws its own block and
/// takes no popup.
#[test]
fn the_failed_module_reads_the_units_domain_and_opens_the_diag_tab() {
    let spec = ModuleId::Failed.spec();
    assert_eq!((spec.name, spec.group, spec.tab, spec.popup), ("failed", GroupKind::Failed, Some("diagnostics"), None));
    assert_eq!(spec.hue, None, "its glyph carries the error role");
    assert!(spec.segment.is_some());
    assert_eq!(Needs::of(&[ModuleId::Failed]), Needs::UNITS);
    assert!(!Needs::of(&[ModuleId::Clock]).contains(Needs::UNITS), "nothing else asks for it");
}

/// `ModuleSpec::name` is the word bar.toml spells (serde's `lowercase` on `ModuleId`).
#[test]
fn names_are_the_bar_toml_spelling() {
    for spec in &MODULES {
        let cfg = alpheus_config::bar::bar_config::BarConfig::from_text(&format!("modules = [\"{}\"]", spec.name))
            .unwrap_or_else(|e| panic!("{}: {e}", spec.name));
        // `network` and `battery` bring their split module after them (`with_split_modules`).
        assert_eq!(cfg.modules.first(), Some(&spec.id), "{}", spec.name);
    }
}

/// The keyboard module asks for the compositor's keyboard fields and nothing else; no other module
/// asks for them. It joins the status block, has no hue, no tab and no popup (display only).
#[test]
fn keyboard_needs_the_keyboard_fields_only() {
    assert_eq!(Needs::of(&[ModuleId::Keyboard]), Needs::KEYBOARD);
    let others: Vec<ModuleId> = MODULES.iter().map(|m| m.id).filter(|m| *m != ModuleId::Keyboard).collect();
    assert!(!Needs::of(&others).contains(Needs::KEYBOARD), "nothing else asks for it");
    let spec = ModuleId::Keyboard.spec();
    assert_eq!((spec.name, spec.group, spec.hue, spec.tab, spec.popup), ("keyboard", GroupKind::Status, None, None, None));
    assert!(spec.segment.is_some());
}
