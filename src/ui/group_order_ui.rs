//! Shared order menus change presentation only; no membership/window actions.
use super::*;
use crate::{custom_groups::Order, dialogs::Item};
pub(super) fn menu(order: Order) -> Item {
    Item::Submenu(
        "Group order".into(),
        vec![
            Item::Action(
                GROUP_ORDER_MANUAL as u32,
                "Manual (default)".into(),
                order == Order::Manual,
            ),
            Item::Action(
                GROUP_ORDER_RECENT as u32,
                "Recently used".into(),
                order == Order::RecentlyUsed,
            ),
        ],
    )
}
pub(super) fn move_items(book: &crate::custom_groups::Book, id: u64) -> Vec<Item> {
    let index = book.groups.iter().position(|g| g.id == id);
    if book.order != Order::Manual {
        return vec![
            Item::Disabled("Move up — select Manual order first".into()),
            Item::Disabled("Move down — select Manual order first".into()),
        ];
    }
    vec![
        if index.is_some_and(|i| i > 0) {
            Item::Action(8, "Move up".into(), false)
        } else {
            Item::Disabled("Move up".into())
        },
        if index.is_some_and(|i| i + 1 < book.groups.len()) {
            Item::Action(9, "Move down".into(), false)
        } else {
            Item::Disabled("Move down".into())
        },
    ]
}
impl App {
    pub(super) unsafe fn set_group_order(&mut self, order: Order) {
        self.cancel_group_drag();
        self.custom_groups.order = order;
        self.save_preferences();
        self.layout();
    }
}
