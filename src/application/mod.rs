//! 各ドメインモデルを呼ぶ順序と、その結果の受け渡しを担当する。

mod cart;
mod checkout;

pub use cart::CartView;
mod expiration;
mod fulfilment;
mod payment;
mod persistence;
mod service;

pub use persistence::{
    DomainResult, PersistentShop, RepositoryError, ShopRepository, UseCaseError,
};

pub use service::{CheckoutService, CheckoutView};

use std::collections::BTreeMap;

use crate::domain::cart::CartDraft;
use crate::domain::fulfilment::Shipment;
use crate::domain::ordering::Checkout;
use crate::domain::reservation::Availability;
use crate::{CartId, CheckoutId, ProductId, SlotId};

#[derive(serde::Serialize, serde::Deserialize, Debug, Default)]
pub struct Shop {
    availability: Availability,
    checkouts: BTreeMap<CheckoutId, Checkout>,
    shipments: BTreeMap<CheckoutId, Shipment>,
    #[serde(default)]
    carts: BTreeMap<CartId, CartDraft>,
    #[serde(default)]
    cart_checkouts: BTreeMap<CheckoutId, CartId>,
}

impl Shop {
    pub fn new(
        stock: impl IntoIterator<Item = (ProductId, u32)>,
        slots: impl IntoIterator<Item = (SlotId, u32)>,
    ) -> Self {
        Self {
            availability: Availability::new(stock, slots),
            ..Self::default()
        }
    }

    pub fn available_stock(&self, product: ProductId) -> u32 {
        self.availability.stock(product)
    }

    pub fn available_slots(&self, slot: SlotId) -> u32 {
        self.availability.slots(slot)
    }
}
