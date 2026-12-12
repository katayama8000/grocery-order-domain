//! 注文手続き中の在庫と配送枠を、ひとまとまりで確保・解放する。

use std::collections::BTreeMap;

use super::{Cart, DomainError, ProductId};

pub const HOLD_SECONDS: u64 = 600;

#[derive(
    serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
)]
pub struct SlotId(pub u64);

#[derive(serde::Serialize, serde::Deserialize, Debug)]
pub(crate) struct Hold {
    cart: Cart,
    slot: SlotId,
    expires_at: u64,
}

impl Hold {
    pub(crate) fn matches(&self, cart: &Cart, slot: SlotId) -> bool {
        &self.cart == cart && self.slot == slot
    }

    pub(crate) fn has_expired(&self, now: u64) -> bool {
        // 期限ちょうども期限切れ。再送で期限は延長しない。
        now >= self.expires_at
    }
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Default)]
pub(crate) struct Availability {
    stock: BTreeMap<ProductId, u32>,
    slots: BTreeMap<SlotId, u32>,
}

impl Availability {
    pub(crate) fn new(
        stock: impl IntoIterator<Item = (ProductId, u32)>,
        slots: impl IntoIterator<Item = (SlotId, u32)>,
    ) -> Self {
        Self {
            stock: stock.into_iter().collect(),
            slots: slots.into_iter().collect(),
        }
    }

    pub(crate) fn stock(&self, product: ProductId) -> u32 {
        self.stock.get(&product).copied().unwrap_or(0)
    }

    pub(crate) fn slots(&self, slot: SlotId) -> u32 {
        self.slots.get(&slot).copied().unwrap_or(0)
    }

    pub(crate) fn reserve(
        &mut self,
        cart: Cart,
        slot: SlotId,
        now: u64,
    ) -> Result<Hold, DomainError> {
        // 在庫と配送枠を先にすべて確認し、片方だけを確保した状態にしない。
        if cart.is_empty() {
            return Err(DomainError::EmptyCart);
        }
        for (&product, &quantity) in cart.items() {
            if self.stock(product) < quantity.get() {
                return Err(DomainError::OutOfStock(product));
            }
        }
        if self.slots(slot) == 0 {
            return Err(DomainError::SlotUnavailable);
        }
        let expires_at = now
            .checked_add(HOLD_SECONDS)
            .ok_or(DomainError::ClockOverflow)?;
        for (&product, &quantity) in cart.items() {
            *self.stock.get_mut(&product).unwrap() -= quantity.get();
        }
        *self.slots.get_mut(&slot).unwrap() -= 1;
        Ok(Hold {
            cart,
            slot,
            expires_at,
        })
    }

    pub(crate) fn release(&mut self, hold: &Hold) {
        for (&product, &quantity) in hold.cart.items() {
            *self.stock.get_mut(&product).unwrap() += quantity.get();
        }
        *self.slots.get_mut(&hold.slot).unwrap() += 1;
    }
}
