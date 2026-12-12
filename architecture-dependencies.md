# WASO試作：依存の方向

矢印 **A → B** は「AのコードがBの型や関数を参照する」という意味。実行時の呼び出し順とは別。

## コード上の依存

```mermaid
flowchart TD
    Main["起動と組み立て：main.rs"]
    API["HTTP API：api.rs"]
    Infra["SQLite実装：infrastructure.rs"]
    DB["SQLite / rusqlite"]
    Domain["業務ルール：domain/"]
    subgraph Application["ユースケース層：application/"]
        Service["CheckoutService：名前付きのユースケース"]
        Port["ShopRepository：保存の契約"]
        Shop["Shop：業務の流れを組み立てる"]
        Service --> Port
        Service --> Shop
    end

    Main --> API
    Main --> Infra
    Main --> Service
    Main -->|初期データのID| Domain
    API -->|ユースケースを呼ぶ| Service
    API -->|汎用のtraitとエラー型| Port
    API -->|入出力で注文IDや状態を使う| Domain
    Shop --> Domain
    Infra -->|契約を実装| Port
    Infra -->|状態の復元・保存| Shop
    Infra --> DB
```

- [API](src/api.rs) はHTTP入力を変換して、`CheckoutService::start_checkout` などのユースケースを呼ぶ。SQLite、トランザクション、現在時刻は扱わない。
- [ユースケース](src/application/service.rs) が、現在時刻を使って処理を進め、保存の段取りを [`PersistentShop`](src/application/persistence.rs) に任せる。同期リポジトリを呼ぶための `spawn_blocking` もここにある。
- **依存性逆転:** `ShopRepository` はユースケース層のtrait。[SQLite実装](src/infrastructure.rs) がそれに従う。SQLite固有のエラーもここで共通の `RepositoryError` に変換し、APIは共通エラーをHTTPステータスに変換する。
- [起動コード](src/main.rs) だけが、HTTP用のユースケースにSQLite実装を渡す。ドメインは外側の層を参照しない。ただし、試作の保存形式向けに一部の型はSerdeでシリアライズする。

## 実行時の流れ：注文を始める例

```mermaid
sequenceDiagram
    participant C as HTTPクライアント
    participant A as API
    participant U as CheckoutService
    participant R as リポジトリ
    participant D as Shopとドメイン

    C->>A: PUT /checkouts/{id}
    A->>U: start_checkout
    U->>R: ShopRepository::transact
    Note over R: トランザクション開始、Shopの状態を復元
    R->>D: 注文開始の処理を実行
    D-->>R: 仮押さえと注文状態を更新
    Note over R: 更新を保存し、コミット
    R-->>U: 処理結果
    U-->>A: 注文の状態または共通エラー
    A-->>C: HTTPレスポンス
```

実行時はユースケースからSQLite実装を呼ぶ。一方でコード上は、SQLite実装がユースケース側の契約に依存している。保存方式を差し替えても、HTTPの処理は変えなくてよい。
