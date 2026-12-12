//! HTTPの入力を名前付きのユースケースに渡し、結果をHTTPレスポンスに変換する。

mod cart;

use std::num::NonZeroU32;

use axum::{
    extract::{Path, State},
    http::StatusCode as Status,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::{
    CheckoutId, CheckoutService, CheckoutState, CheckoutView, DomainError, Fulfilment,
    PaymentOutcome, ProductId, RepositoryError, ShopRepository, SlotId, UseCaseError,
};

pub fn router<R: ShopRepository + Send + Sync + 'static>(service: CheckoutService<R>) -> Router {
    Router::new()
        .merge(cart::routes::<R>())
        .route("/checkouts/{id}", get(status::<R>).put(start::<R>))
        .route("/checkouts/{id}/actions/{action}", post(action::<R>))
        .route("/checkouts/{id}/payment/result", post(payment_result::<R>))
        .route("/holds/expire", post(expire_holds::<R>))
        .with_state(service)
}

#[derive(Deserialize)]
struct CheckoutRequest {
    slot_id: u64,
    items: Vec<Line>,
}

#[derive(Deserialize)]
struct Line {
    product_id: u64,
    quantity: NonZeroU32,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum PaymentResult {
    Unknown,
    Declined,
    Succeeded,
}

#[derive(Deserialize)]
struct PaymentRequest {
    outcome: PaymentResult,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    BeginPayment,
    Pack,
    HandOff,
    Deliver,
}

#[derive(Serialize)]
struct CheckoutResponse {
    checkout_id: u64,
    state: &'static str,
    fulfilment: Option<&'static str>,
}

impl From<CheckoutView> for CheckoutResponse {
    fn from(view: CheckoutView) -> Self {
        let state = match view.state {
            CheckoutState::Held => "held",
            CheckoutState::AwaitingPayment => "awaiting_payment",
            CheckoutState::Confirmed => "confirmed",
            CheckoutState::Declined => "declined",
            CheckoutState::Expired { .. } => "expired",
            CheckoutState::RefundRequired => "refund_required",
        };
        let fulfilment = view.fulfilment.map(|progress| match progress {
            Fulfilment::Picking => "picking",
            Fulfilment::Packed => "packed",
            Fulfilment::InTransit => "in_transit",
            Fulfilment::Delivered => "delivered",
        });
        Self {
            checkout_id: view.checkout_id.0,
            state,
            fulfilment,
        }
    }
}

async fn start<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path(id): Path<u64>,
    Json(input): Json<CheckoutRequest>,
) -> Result<Json<CheckoutResponse>, ApiError> {
    let items = input
        .items
        .into_iter()
        .map(|line| (ProductId(line.product_id), line.quantity));
    Ok(Json(
        service
            .start_checkout(CheckoutId(id), SlotId(input.slot_id), items)
            .await?
            .into(),
    ))
}

async fn status<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path(id): Path<u64>,
) -> Result<Json<CheckoutResponse>, ApiError> {
    Ok(Json(service.checkout(CheckoutId(id)).await?.into()))
}

async fn action<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path((id, action)): Path<(u64, Action)>,
) -> Result<Json<CheckoutResponse>, ApiError> {
    let id = CheckoutId(id);
    let view = match action {
        Action::BeginPayment => service.begin_payment(id).await,
        Action::Pack => service.pack(id).await,
        Action::HandOff => service.hand_off(id).await,
        Action::Deliver => service.deliver(id).await,
    }?;
    Ok(Json(view.into()))
}

async fn payment_result<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
    Path(id): Path<u64>,
    Json(input): Json<PaymentRequest>,
) -> Result<Json<CheckoutResponse>, ApiError> {
    let outcome = match input.outcome {
        PaymentResult::Unknown => PaymentOutcome::Unknown,
        PaymentResult::Declined => PaymentOutcome::Declined,
        PaymentResult::Succeeded => PaymentOutcome::Succeeded,
    };
    Ok(Json(
        service
            .record_payment(CheckoutId(id), outcome)
            .await?
            .into(),
    ))
}

async fn expire_holds<R: ShopRepository + Send + Sync + 'static>(
    State(service): State<CheckoutService<R>>,
) -> Result<Status, ApiError> {
    service.expire_holds().await?;
    Ok(Status::NO_CONTENT)
}

struct ApiError(UseCaseError);

impl From<UseCaseError> for ApiError {
    fn from(error: UseCaseError) -> Self {
        Self(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        use DomainError::*;
        use UseCaseError::*;
        let (status, code) = match self.0 {
            DuplicateProduct => (Status::UNPROCESSABLE_ENTITY, "duplicate_product"),
            Domain(EmptyCart) => (Status::UNPROCESSABLE_ENTITY, "empty_cart"),
            Domain(UnknownCheckout) => (Status::NOT_FOUND, "unknown_checkout"),
            Domain(UnknownCart) => (Status::NOT_FOUND, "unknown_cart"),
            Domain(SlotNotSelected) => (Status::UNPROCESSABLE_ENTITY, "slot_not_selected"),
            Domain(OutOfStock(_)) => (Status::CONFLICT, "out_of_stock"),
            Domain(SlotUnavailable) => (Status::CONFLICT, "slot_unavailable"),
            Domain(CheckoutConflict) => (Status::CONFLICT, "checkout_conflict"),
            Domain(InvalidTransition) => (Status::CONFLICT, "invalid_transition"),
            Repository(RepositoryError::Unavailable) => {
                (Status::SERVICE_UNAVAILABLE, "repository_busy")
            }
            Domain(ClockOverflow) | Repository(RepositoryError::Failed) | Internal => {
                (Status::INTERNAL_SERVER_ERROR, "internal_error")
            }
        };
        (status, Json(serde_json::json!({ "error": code }))).into_response()
    }
}
