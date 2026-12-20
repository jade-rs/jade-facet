# 入金への売上の割り当てを検証する

`facet_verify::check_allocations` は、指定した割り当て案をまとめて検証します。候補を列挙せず、台帳も更新しません。

[入力例](../examples/confirmation.json) では、入金 B01 の10万円に売上 A01 の6万円と A02 の4万円を割り当てられます。[割り当て案](../examples/choices.json) は次の配列です。

```json
[
  {"payment":"B01","sales":["A01","A02"]},
  {"payment":"B02","sales":["A03"]}
]
```

## 検証結果

`issues` が空なら、指定した割り当てはすべて条件を満たします。未指定の入金や売上が残っていても構いません。空の案 `[]` も有効です。1件の入金に対して売上を0件指定した場合は `size` が返ります。

問題ごとに `code`、入金 ID の `payment`、売上 ID の `sale`、日本語の説明 `message` が返ります。入金全体の問題では `sale` は `null` です。

| code | 原因 |
| --- | --- |
| `unknown_payment` | 指定した入金が存在しない |
| `unknown_sale` | 指定した売上が存在しない |
| `reused_payment` | 同じ入金を複数回指定した |
| `reused_sale` | 同じ売上を同一の入金内または複数の入金で再利用した |
| `size` | 1件の入金に指定した売上が1〜3件の範囲外 |
| `group` | 売上と入金のグループが異なる |
| `minimum` | 売上の金額が `query.min_yen` 未満 |
| `amount` | 売上合計が入金額と一致しない |

Z3 は売上合計を桁数に上限のない整数で計算し、割り当て案全体が条件を満たすか判定します。Rust 側は個々の問題を列挙します。両者の合否が異なる場合は `Err` を返します。

## 検証できない場合

入力元の売上と入金はそれぞれ ID が一意で、ID とグループが空白でないことが必要です。違反すると `Err` を返します。売上と入金で同じ ID を使うことはできます。

空の案を含めて `PATH` 上の `z3` が必要です。起動できない場合、タイムアウトした場合、判定が得られない場合は `Err` を返します。

## 検証の再現

[Quint 仕様](../specs/allocation.qnt) のケースごとに、[ドライバー](../examples/allocation_driver.rs) が公開 API から取得した問題コードの配列を Tenkei が比較します。

```sh
cargo test --locked -p facet-verify
quint test specs/allocation.qnt --out-itf 'specs/{test}.itf.json'
cargo build --locked --example allocation_driver
"${TENKEI:-tenkei}" conform facet.allocation --trace specs/allocationTest.itf.json -- \
  "${CARGO_TARGET_DIR:-target}/debug/examples/allocation_driver"
```
