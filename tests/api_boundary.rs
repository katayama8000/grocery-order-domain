use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use grocery_order_domain::{
    api, CheckoutService, DomainResult, ProductId, RepositoryError, Shop, ShopRepository, SlotId,
};
use std::sync::Mutex;
use tower::ServiceExt;

struct MemoryRepository(Mutex<Shop>);

impl ShopRepository for MemoryRepository {
    fn transact<T>(
        &self,
        change: impl FnOnce(&mut Shop) -> DomainResult<T>,
    ) -> Result<DomainResult<T>, RepositoryError> {
        let mut shop = self.0.lock().map_err(|_| RepositoryError::Failed)?;
        Ok(change(&mut shop))
    }
}

#[tokio::test]
async fn api_can_run_without_a_sqlite_repository() {
    let app = api::router(CheckoutService::new(MemoryRepository(Mutex::new(
        Shop::new([(ProductId(1), 1)], [(SlotId(1), 1)]),
    ))));
    let request = Request::put("/checkouts/1")
        .header("Content-Type", "application/json")
        .body(Body::from(
            r#"{"slot_id":1,"items":[{"product_id":1,"quantity":1}]}"#,
        ))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 1000).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&body).unwrap()["state"],
        "held"
    );
}

struct BusyRepository;

impl ShopRepository for BusyRepository {
    fn transact<T>(
        &self,
        _: impl FnOnce(&mut Shop) -> DomainResult<T>,
    ) -> Result<DomainResult<T>, RepositoryError> {
        Err(RepositoryError::Unavailable)
    }
}

#[tokio::test]
async fn api_translates_the_port_error_without_sqlite_types() {
    let app = api::router(CheckoutService::new(BusyRepository));
    let request = Request::get("/checkouts/1").body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}
