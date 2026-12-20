# Jade Facet

Facet は売上明細をグループごとに集計し、入金と照合する Rust ライブラリと CLI です。JSON で保存した条件を再実行し、照合結果と役員承認の要否を JSON または印刷用 HTML で出力します。

## サンプルを実行する

Rust 2024 に対応した Cargo を使います。検証コマンドと全テストには PATH 上の Z3 が必要です。

```sh
cargo run --locked -- run examples/settlement.json
cargo run --locked -- report examples/settlement.json > settlement.html
cargo run --locked -- verify examples/settlement.json
```

G1 の売上 A01 と A02 は合計10万円で、入金 B01 と一致します。G2 は売上100万円に対して入金が1円不足するため、帳票に「要確認」「必要」と表示されます。

## CSV の売上と入金を読み込む

設定ファイルに `query` と `rule` を保存し、売上、入金の順で CSV を渡します。次のコマンドは JSON のサンプルと同じ結果を返します。

```sh
cargo run --locked -- run examples/csv/config.json examples/csv/sales.csv examples/csv/payments.csv
```

各 CSV の先頭行に `id`、`group`、`yen` を各1列ずつ指定します。列の順序は自由です。データがない場合もヘッダーは必要です。金額には桁区切りのない整数を使います。

## 入金照合の仕様

[入力例](examples/settlement.json) の金額はすべて円単位の非負整数です。上限は Rust の `u64::MAX` です。未知のフィールド、空白だけの ID やグループ名、同じ表での ID 重複はエラーになります。キーは前後の空白も含めて完全一致で比較します。

| 処理 | 契約 |
| --- | --- |
| facet-query | 全売上の ID を検査し、各明細の金額が `query.min_yen` 以上のものを残します。`group` ごとに合計し、オーバーフロー時は処理を中止します。 |
| facet-match | 売上集計と入金の両方に現れるキーと片方だけのキーを辞書順に出します。グループ内の売上 ID は入力順です。入金は各グループ最大1件です。両側が存在し、金額が等しいときだけ `matched` が真になります。欠けた側の金額は0、売上 ID は空配列、入金 ID は null です。 |
| facet-rules | 照合結果にかかわらず、集計後の売上額が `rule.executive_at` 以上なら `executive` が真になります。 |
| facet-report | 同じ判定結果を JSON と日本語の HTML 帳票で共有します。HTML では ID やキーをテキストとしてエスケープします。 |
| facet-verify | `verify` は売上額が100万円以上で承認を省略できる入力を Z3 で探します。反例があれば最小金額を表示し、エラー終了します。 |

`run` と `report` は不一致も正常な結果として返します。検証は明示的に実行します。`verify` は単一のしきい値ルールだけを検査します。Z3 が未導入、タイムアウト、応答不明の場合も失敗します。入力の照合や Rust 実装全体の証明は行いません。

## Quint と Tenkei で仕様を照合する

[Quint 仕様](specs/settlement.qnt) は売上2件と入金1件を持つ独立した5ケースを定義します。[ドライバー](examples/driver.rs) は入力だけを受け取り、公開 API の結果を返します。[Tenkei](https://github.com/bokuweb/tenkei) の Rust CLI で保存済み履歴と比較します。

```sh
cargo test --locked --workspace
TENKEI=/path/to/tenkei/target/debug/tenkei ./scripts/conform.sh
```

仕様を変更したら Quint で履歴を再生成し、期待値の差分を確認してから照合を再実行します。

```sh
quint test specs/settlement.qnt --out-itf 'specs/{test}.itf.json'
```

この初版は照合キーを入力で指定します。金額からの候補探索、Excel や M 言語の取り込み、汎用決定表、PDF 出力は未対応です。
