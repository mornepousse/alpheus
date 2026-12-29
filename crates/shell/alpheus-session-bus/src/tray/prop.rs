//! `Prop`, an item property the host reads.

/// The item properties the host reads, one `Get` each (never `GetAll`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Prop {
    Id,
    Title,
    Status,
    IconName,
    AttentionIconName,
    ToolTip,
    Menu,
    ItemIsMenu,
}

impl Prop {
    pub const ALL: [Prop; 8] =
        [Prop::Id, Prop::Title, Prop::Status, Prop::IconName, Prop::AttentionIconName, Prop::ToolTip, Prop::Menu, Prop::ItemIsMenu];

    pub fn name(self) -> &'static str {
        match self {
            Prop::Id => "Id",
            Prop::Title => "Title",
            Prop::Status => "Status",
            Prop::IconName => "IconName",
            Prop::AttentionIconName => "AttentionIconName",
            Prop::ToolTip => "ToolTip",
            Prop::Menu => "Menu",
            Prop::ItemIsMenu => "ItemIsMenu",
        }
    }

    pub(super) fn bit(self) -> u8 {
        1 << (self as u8)
    }
}
