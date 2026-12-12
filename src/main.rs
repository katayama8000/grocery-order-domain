use grocery_order_domain::{
    api, infrastructure::SqliteShopRepository, CheckoutService, ProductId, Shop, SlotId,
};
use std::net::Ipv4Addr;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::var_os("WASO_DB_PATH").unwrap_or_else(|| "waso.sqlite3".into());
    let initial = Shop::new([(ProductId(1), 10), (ProductId(2), 5)], [(SlotId(1), 10)]);
    let repository = SqliteShopRepository::open(path, &initial)
        .map_err(|error| std::io::Error::other(format!("Could not open database: {error:?}")))?;
    let port = std::env::var("WASO_PORT")
        .ok()
        .map(|port| port.parse())
        .transpose()?
        .unwrap_or(3000);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("Listening on http://{}", listener.local_addr()?);
    axum::serve(listener, api::router(CheckoutService::new(repository))).await?;
    Ok(())
}
