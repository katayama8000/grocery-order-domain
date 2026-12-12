//! 購入前のカート。商品と希望配送枠を記録するが、在庫や枠は確保しない。

use super::{Cart, DomainError, ProductId, SlotId};
use std::num::NonZeroU32;

#[derive(
    serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
)]
pub struct CartId(pub u64);

#[derive(serde::Serialize, serde::Deserialize, Debug, Default)]
pub(crate) struct CartDraft {
    items: Cart,
    preferred_slot: Option<SlotId>,
}

impl CartDraft {
    pub(crate) fn set_quantity(&mut self, product: ProductId, quantity: NonZeroU32) {
        self.items.set_quantity(product, quantity);
    }

    pub(crate) fn remove(&mut self, product: ProductId) {
        self.items.remove(product);
    }

    pub(crate) fn select_slot(&mut self, slot: SlotId) {
        self.preferred_slot = Some(slot);
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = (ProductId, NonZeroU32)> + '_ {
        self.items
            .items()
            .map(|(&product, &quantity)| (product, quantity))
    }

    pub(crate) fn preferred_slot(&self) -> Option<SlotId> {
        self.preferred_slot
    }

    pub(crate) fn snapshot_for_checkout(&self) -> Result<(Cart, SlotId), DomainError> {
        let slot = self.preferred_slot.ok_or(DomainError::SlotNotSelected)?;
        Ok((self.items.clone(), slot))
    }
}
