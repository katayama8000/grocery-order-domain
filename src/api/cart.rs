//! 購入前のカート編集と、保存したカートから購入に進むHTTPの入口。

use super::{ApiError, CheckoutResponse};
use crate::{CartId, CartView, CheckoutId, CheckoutService, ProductId, ShopRepository, SlotId};
use axum::{
    extract::{Path, State},
    routing::{get, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

pub(super) fn routes<R: ShopRepository + Send + Sync + 'static>() -> Router<CheckoutService<R>> {
    Router::new()
        .route("/carts/{id}", get(read::<R>).put(create::<R>))
        .route(
            "/carts/{id}/items/{product_id}",
            put(set_item::<R>).delete(remove_item::<R>),
        )
        .route("/carts/{id}/delivery-slot", put(select_slot::<R>))
        .route("/carts/{id}/checkout/{checkout_id}", put(checkout::<R>))
}

#[derive(Deserialize)]
struct Quantity {
    quantity: NonZeroU32,
}

#[derive(Deserialize)]
struct Slot {
    slot_id: u64,
}

#[derive(Serialize)]
struct Item {
    product_id: u64,
    quantity: u32,
}

#[derive(Serialize)]
struct CartResponse {
    cart_id: u64,
    preferred_slot_id: Option<u64>,
    items: Vec<Item>,
}

impl From<CartView> for CartResponse {
    fn from(cart: CartView) -> Self {
        Self {
            cart_id: cart.cart_id.0,
            preferred_slot_id: cart.preferred_slot.map(|slot| slot.0),
            items: cart
                .items
                .into_iter()
                .map(|(id, quantity)| Item {
                    product_id: id.0,
                    quantity: quantity.get(),
                })
                .collect(),
        }
    }
}

async fn create<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path(id): Path<u64>,
) -> Result<Json<CartResponse>, ApiError> {
    Ok(Json(service.create_cart(CartId(id)).await?.into()))
}

async fn read<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path(id): Path<u64>,
) -> Result<Json<CartResponse>, ApiError> {
    Ok(Json(service.cart(CartId(id)).await?.into()))
}

async fn set_item<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path((id, product)): Path<(u64, u64)>,
    Json(input): Json<Quantity>,
) -> Result<Json<CartResponse>, ApiError> {
    Ok(Json(
        service
            .change_cart_quantity(CartId(id), ProductId(product), input.quantity)
            .await?
            .into(),
    ))
}

async fn remove_item<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path((id, product)): Path<(u64, u64)>,
) -> Result<Json<CartResponse>, ApiError> {
    Ok(Json(
        service
            .remove_cart_item(CartId(id), ProductId(product))
            .await?
            .into(),
    ))
}

async fn select_slot<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path(id): Path<u64>,
    Json(input): Json<Slot>,
) -> Result<Json<CartResponse>, ApiError> {
    Ok(Json(
        service
            .select_cart_slot(CartId(id), SlotId(input.slot_id))
            .await?
            .into(),
    ))
}

async fn checkout<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path((id, checkout)): Path<(u64, u64)>,
) -> Result<Json<CheckoutResponse>, ApiError> {
    Ok(Json(
        service
            .start_checkout_from_cart(CartId(id), CheckoutId(checkout))
            .await?
            .into(),
    ))
}
