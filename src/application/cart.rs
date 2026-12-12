//! カートを編集し、購入開始時にその時点の商品と希望枠を使う。

use super::{CheckoutService, CheckoutView, DomainResult, Shop, ShopRepository, UseCaseError};
use crate::domain::cart::CartDraft;
use crate::{CartId, CheckoutId, CheckoutState, DomainError, ProductId, SlotId};
use std::num::NonZeroU32;

pub struct CartView {
    pub cart_id: CartId,
    pub preferred_slot: Option<SlotId>,
    pub items: Vec<(ProductId, NonZeroU32)>,
}

impl Shop {
    fn cart_mut(&mut self, id: CartId) -> DomainResult<&mut CartDraft> {
        self.carts.get_mut(&id).ok_or(DomainError::UnknownCart)
    }

    fn cart_view(&self, id: CartId) -> DomainResult<CartView> {
        let draft = self.carts.get(&id).ok_or(DomainError::UnknownCart)?;
        Ok(CartView {
            cart_id: id,
            preferred_slot: draft.preferred_slot(),
            items: draft.items().collect(),
        })
    }

    pub fn create_cart(&mut self, id: CartId) -> DomainResult<CartView> {
        self.carts.entry(id).or_default();
        self.cart_view(id)
    }

    pub fn change_cart_quantity(
        &mut self,
        id: CartId,
        product: ProductId,
        quantity: NonZeroU32,
    ) -> DomainResult<CartView> {
        self.cart_mut(id)?.set_quantity(product, quantity);
        self.cart_view(id)
    }

    pub fn remove_cart_item(&mut self, id: CartId, product: ProductId) -> DomainResult<CartView> {
        self.cart_mut(id)?.remove(product);
        self.cart_view(id)
    }

    pub fn select_cart_slot(&mut self, id: CartId, slot: SlotId) -> DomainResult<CartView> {
        self.cart_mut(id)?.select_slot(slot);
        self.cart_view(id)
    }

    pub fn start_checkout_from_cart(
        &mut self,
        cart_id: CartId,
        id: CheckoutId,
        now: u64,
    ) -> DomainResult<CheckoutState> {
        // 再送は元の購入手続きへ戻す。編集後のカートで仮押さえを取り直さない。
        if let Some(origin) = self.cart_checkouts.get(&id) {
            if *origin != cart_id {
                return Err(DomainError::CheckoutConflict);
            }
            self.expire_holds(now);
            return self.checkout_state(id);
        }
        if self.checkouts.contains_key(&id) {
            return Err(DomainError::CheckoutConflict);
        }
        let (cart, slot) = self
            .carts
            .get(&cart_id)
            .ok_or(DomainError::UnknownCart)?
            .snapshot_for_checkout()?;
        let state = self.start_checkout(id, cart, slot, now)?;
        self.cart_checkouts.insert(id, cart_id);
        Ok(state)
    }
}

impl<R: ShopRepository + Send + Sync + 'static> CheckoutService<R> {
    pub async fn create_cart(&self, id: CartId) -> Result<CartView, UseCaseError> {
        self.run(move |shop, _| shop.create_cart(id)).await
    }

    pub async fn cart(&self, id: CartId) -> Result<CartView, UseCaseError> {
        self.run(move |shop, _| shop.cart_view(id)).await
    }

    pub async fn change_cart_quantity(
        &self,
        id: CartId,
        product: ProductId,
        quantity: NonZeroU32,
    ) -> Result<CartView, UseCaseError> {
        self.run(move |shop, _| shop.change_cart_quantity(id, product, quantity))
            .await
    }

    pub async fn remove_cart_item(
        &self,
        id: CartId,
        product: ProductId,
    ) -> Result<CartView, UseCaseError> {
        self.run(move |shop, _| shop.remove_cart_item(id, product))
            .await
    }

    pub async fn select_cart_slot(
        &self,
        id: CartId,
        slot: SlotId,
    ) -> Result<CartView, UseCaseError> {
        self.run(move |shop, _| shop.select_cart_slot(id, slot))
            .await
    }

    pub async fn start_checkout_from_cart(
        &self,
        cart: CartId,
        id: CheckoutId,
    ) -> Result<CheckoutView, UseCaseError> {
        self.run(move |shop, now| {
            shop.start_checkout_from_cart(cart, id, now)?;
            CheckoutView::read(shop, id)
        })
        .await
    }
}
