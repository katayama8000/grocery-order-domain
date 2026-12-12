# Leanで注文のルールを検証する

ルートで `sh proofs/check.sh` を実行する。Leanは `proofs/lean-toolchain` に記載したバージョンを使う。elan以外で用意した場合は `LEAN_BIN=/absolute/path/to/lean sh proofs/check.sh` でも実行できる。追加のLeanパッケージやDBは不要。

1. Leanで「新規の注文確定には結果待ちの決済の成功が必要」「失効後の成功は返金対象」「失効は二度適用しても同じ」「600秒の境界」を証明する。
2. Leanから7状態×3決済結果の21件、7状態の失効、仮押さえ期限の前・ちょうど・後を6件、合計34件出力する。
3. その期待値を実際のRustの `CheckoutState::apply_payment`、`CheckoutState::expire`、`Hold::has_expired` に照合する。これらは試作の注文処理が使う関数で、テスト専用の書き直しではない。

Leanが証明するのはLeanで書いた仕様。CharonやAeneasでRustを翻訳して証明しているわけではない。決済と失効の状態表は全組み合わせを照合するが、Rustの期限判定は境界の例を比較する。DBの並行処理、実際の返金、HTTPは対象外。
