//! 購入手続きを開始する。同じIDの再送では、在庫と配送枠を取り直さない。

use super::Shop;

use crate::domain::ordering::Checkout;
use crate::{Cart, CheckoutId, CheckoutState, DomainError, SlotId};

impl Shop {
    pub fn start_checkout(
        &mut self,
        id: CheckoutId,
        cart: Cart,
        slot: SlotId,
        now: u64,
    ) -> Result<CheckoutState, DomainError> {
        // 期限切れを先に解放する。同じ購入手続きの再送では新しい仮押さえを作らない。
        self.expire_holds(now);
        if let Some(checkout) = self.checkouts.get(&id) {
            return checkout.retry(&cart, slot);
        }

        let hold = self.availability.reserve(cart, slot, now)?;
        self.checkouts.insert(id, Checkout::new(hold));
        Ok(CheckoutState::Held)
    }

    pub fn checkout_state(&self, id: CheckoutId) -> Result<CheckoutState, DomainError> {
        self.checkouts
            .get(&id)
            .map(Checkout::state)
            .ok_or(DomainError::UnknownCheckout)
    }
}
