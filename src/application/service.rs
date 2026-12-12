//! HTTPなどの呼び出し側に、保存方法を意識せず使えるユースケースを提供する。

use std::{
    collections::BTreeSet,
    num::NonZeroU32,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use super::{DomainResult, PersistentShop, Shop, ShopRepository, UseCaseError};
use crate::{
    Cart, CheckoutId, CheckoutState, DomainError, Fulfilment, PaymentOutcome, ProductId, SlotId,
};

pub struct CheckoutView {
    pub checkout_id: CheckoutId,
    pub state: CheckoutState,
    pub fulfilment: Option<Fulfilment>,
}

impl CheckoutView {
    pub(super) fn read(shop: &Shop, id: CheckoutId) -> DomainResult<Self> {
        Ok(Self {
            checkout_id: id,
            state: shop.checkout_state(id)?,
            fulfilment: shop.fulfilment(id)?,
        })
    }
}

pub struct CheckoutService<R>(Arc<PersistentShop<R>>);

impl<R> Clone for CheckoutService<R> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<R: ShopRepository + Send + Sync + 'static> CheckoutService<R> {
    pub fn new(repository: R) -> Self {
        Self(Arc::new(PersistentShop::new(repository)))
    }

    pub async fn start_checkout(
        &self,
        id: CheckoutId,
        slot: SlotId,
        items: impl IntoIterator<Item = (ProductId, NonZeroU32)>,
    ) -> Result<CheckoutView, UseCaseError> {
        let mut cart = Cart::default();
        let mut products = BTreeSet::new();
        for (product, quantity) in items {
            if !products.insert(product) {
                return Err(UseCaseError::DuplicateProduct);
            }
            cart.set_quantity(product, quantity);
        }
        self.run(move |shop, now| {
            shop.start_checkout(id, cart, slot, now)?;
            CheckoutView::read(shop, id)
        })
        .await
    }

    pub async fn checkout(&self, id: CheckoutId) -> Result<CheckoutView, UseCaseError> {
        self.run(move |shop, _| CheckoutView::read(shop, id)).await
    }

    pub async fn begin_payment(&self, id: CheckoutId) -> Result<CheckoutView, UseCaseError> {
        self.run(move |shop, now| {
            shop.begin_payment(id, now)?;
            CheckoutView::read(shop, id)
        })
        .await
    }

    pub async fn record_payment(
        &self,
        id: CheckoutId,
        outcome: PaymentOutcome,
    ) -> Result<CheckoutView, UseCaseError> {
        self.run(move |shop, now| {
            shop.record_payment(id, outcome, now)?;
            CheckoutView::read(shop, id)
        })
        .await
    }

    pub async fn pack(&self, id: CheckoutId) -> Result<CheckoutView, UseCaseError> {
        self.fulfil(id, Shop::pack).await
    }

    pub async fn hand_off(&self, id: CheckoutId) -> Result<CheckoutView, UseCaseError> {
        self.fulfil(id, Shop::hand_off).await
    }

    pub async fn deliver(&self, id: CheckoutId) -> Result<CheckoutView, UseCaseError> {
        self.fulfil(id, Shop::deliver).await
    }

    pub async fn expire_holds(&self) -> Result<(), UseCaseError> {
        self.run(|shop, now| {
            shop.expire_holds(now);
            Ok(())
        })
        .await
    }

    async fn fulfil(
        &self,
        id: CheckoutId,
        change: fn(&mut Shop, CheckoutId) -> DomainResult<()>,
    ) -> Result<CheckoutView, UseCaseError> {
        self.run(move |shop, _| {
            change(shop, id)?;
            CheckoutView::read(shop, id)
        })
        .await
    }

    pub(super) async fn run<T: Send + 'static>(
        &self,
        action: impl FnOnce(&mut Shop, u64) -> DomainResult<T> + Send + 'static,
    ) -> Result<T, UseCaseError> {
        let shop = Arc::clone(&self.0);
        // 同期リポジトリを別スレッドで実行する。時刻はトランザクション開始後に読む。
        tokio::task::spawn_blocking(move || {
            shop.execute(|state| {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(|_| DomainError::ClockOverflow)?
                    .as_secs();
                action(state, now)
            })
        })
        .await
        .map_err(|_| UseCaseError::Internal)?
    }
}
