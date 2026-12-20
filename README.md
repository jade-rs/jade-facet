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

## 入金ごとに売上の候補を探す

```sh
cargo run --locked -- suggest examples/suggestions.json
cargo run --locked -- suggest examples/csv/config.json examples/csv/sales.csv examples/csv/payments.csv
```

[候補探索の例](examples/suggestions.json) では、入金 B01 の10万円に対して `[["A03"], ["A01", "A02"]]` が返ります。B02 の20万円には3件すべてが必要です。B03 の99,999円には候補がありません。

`suggest` は入金を入力順に処理します。同じ `group` で `query.min_yen` 以上の売上から、合計が入金額と一致する1〜3件の組み合わせを列挙します。1候補内で同じ行は使いません。0円の売上も条件を満たせば含みます。候補は件数の少ない順、同数なら売上の行番号の辞書順です。1入金で100候補を超えると、部分結果を出さずにエラー終了します。

同じグループに複数の入金を指定できます。各入金は独立しているため、同じ売上が別の入金の候補にも現れます。`suggest` では消し込みを行いません。Rust では `facet_match::suggest(&job.query, &job.sales, &job.payments)` を呼びます。

## 選んだ候補を消し込む

[入金データ](examples/confirmation.json) から候補を確認し、[選択ファイル](examples/choices.json) に入金 ID と売上 ID の組み合わせを保存します。

```sh
cargo run --locked -- suggest examples/confirmation.json
cargo run --locked -- confirm examples/choices.json examples/confirmation.json
```

B01 に A01 と A02、B02 に A03 を割り当てます。`confirmed` にはこの2件が入ります。`remaining` には B03 と B04 が残ります。どちらも売上が使用済みなので候補は空です。`executive` は各入金の役員承認の要否を示します。実際の承認は記録しません。

選択ファイルは `{"payment":"B01","sales":["A01","A02"]}` 形式の要素を並べた JSON 配列です。CSV も使えます。

```sh
cargo run --locked -- confirm examples/choices.json examples/csv/config.json examples/csv/sales.csv examples/csv/payments.csv
```

この CSV 例では B02 の入金が売上より1円少ないため、2件目で失敗します。1件でも不正なら CLI は標準出力に部分結果を出さず、選択の位置と理由を標準エラーに出します。

- 売上 ID の順序を変えて同じ選択を再送しても、確定行は増えません。出力は入金と売上それぞれの入力順です。
- 候補にない組み合わせ、同じ ID の重複、確定済み入金への別の割り当て、使用済み売上の再利用を拒否します。
- 単発の `confirm` は毎回入力から台帳を再構築します。元データと選択ファイルを一緒に保管してください。別の実行との間で台帳を共有しません。
- Rust の `facet_match::Ledger::confirm` は初回に `Outcome::Confirmed`、再送に `Outcome::Replayed` を返します。拒否した場合、直前の台帳を維持します。

## 消し込みを保存して取り消す

`book` はローカルの専用ディレクトリに台帳を保存します。新しい保存先を指定してください。既存の台帳は初期化できません。

```sh
cargo run --locked -- book init target/demo-book examples/confirmation.json
cargo run --locked -- book confirm target/demo-book 0 examples/choices.json
cargo run --locked -- book cancel target/demo-book 1 B01
cargo run --locked -- book show target/demo-book
```

初期版は0です。B01 と B02 をまとめて確定すると版が1に進みます。B01 を取り消すと版は2になり、B02 は確定済みのままです。A01 と A02 が解放され、B04 に A01 を割り当てられます。

`book init` には JSON の代わりに設定ファイル、売上 CSV、入金 CSV の3パスも渡せます。初期化時の入力と各版の確定内容を `book.json` に平文で保存します。元ファイルの変更は反映しません。

- 更新には `book show` が返す `revision` を指定します。現在の版で同じ確定を繰り返しても版は進みません。古い版、未確定の入金の取り消し、空の選択、競合する選択は拒否します。
- 同じ台帳への更新は `book.lock` で排他制御し、一時ファイルを書き終えてから台帳を置き換えます。操作中に応答が途切れたら、`book show` で保存状態を確認してください。古い操作の版番号だけを差し替えて再送すると、後から確定した内容を取り消すおそれがあります。
- Rust では `jade_facet::book::Book` の `confirm`、`cancel`、`view` を使います。ファイルの保存とロックは CLI が担当します。

## 変更履歴を確認して過去の状態を復元する

上の例で B01 を取り消した直後の台帳を使います。現在の版は2です。

```sh
cargo run --locked -- book history target/demo-book
cargo run --locked -- book show target/demo-book 1
cargo run --locked -- book restore target/demo-book 2 1
```

`history` は参照可能な最初の版を `base_revision` に、その後の変更を `entries` に返します。各変更には版番号、操作名、変更後の確定一覧が含まれます。復元の場合は復元元の版も `source_revision` に記録します。`show DIR REV` は指定した版の確定内容と残りの候補を表示します。

`restore DIR 現在の版 復元元の版` は台帳全体の確定内容を復元します。例では B01 と B02 が確定した状態を版3として保存し、版2も引き続き参照できます。復元元が現在と同じ内容なら版は進みません。現在の版が古い場合や復元元が存在しない場合は更新を拒否します。

旧形式の台帳は、保存されている版から履歴を開始します。それ以前の版は復元できません。履歴は台帳と同じファイルに保存するため、版数と確定件数に応じて容量が増えます。ファイルを失うと履歴も失われます。

Rust API では `Book::history`、`Book::at`、`Book::restore` を使います。

## 操作者を記録し、保管済みの台帳と照合する

`book confirm`、`book cancel`、`book restore` の末尾に `--actor 名前` を指定できます。空白だけの名前や制御文字を含む名前は拒否します。CLI は版が進んだときだけ、履歴の `audit` に次の値を保存します。

| 項目 | 内容 |
| --- | --- |
| `actor` | 申告された名前。省略時は null |
| `recorded_at_ms` | 端末の時計で取得した Unix 時刻。単位はミリ秒 |

名前の本人確認は行いません。端末の時刻が戻る場合もあるため、変更順の判断には版番号を使います。過去の記録に `audit` がなければそのまま残します。Rust から記録を付ける場合は `Book::update` に `Update` と `Some(Audit { actor, recorded_at_ms })` を渡します。

次の例は版1の台帳をコピーし、版2に進んだ後で版1までの履歴を照合します。新しい保存先で実行してください。

```sh
cargo run --locked -- book init target/audit-book examples/confirmation.json
cargo run --locked -- book confirm target/audit-book 0 examples/choices.json --actor 田中
cp -n target/audit-book/book.json target/reviewed.json
cargo run --locked -- book cancel target/audit-book 1 B01 --actor Lee
cargo run --locked -- book history target/audit-book
cargo run --locked -- book check target/audit-book target/reviewed.json
```

成功時は `checked_through` に照合した版番号が返ります。`book check` は入力データ、ルール、履歴の開始版、保管した版までの操作と確定内容を比較します。相違や履歴の欠落があればエラー終了します。保管した版の後に追加された更新は、台帳内での整合性だけを検査します。

実運用では、確認済みの `book.json` を台帳の編集者が変更できない場所に保管してください。比較用のコピーにも明細と操作者名が含まれます。両方を書き換えられた場合や、比較用のコピーを作る前に行われた変更は検出できません。

## 売上額と照合結果で承認を判定する

[承認決定表](examples/approval-table.json) は100万円未満で入金が一致した場合だけ役員承認を省略します。まず表全体を検査し、成功したら照合結果に適用します。

```sh
cargo run --locked -- check-table examples/approval-table.json &&
  cargo run --locked -- decide examples/approval-table.json examples/settlement.json
```

出力には適用した行の `rule_id` と承認の要否を示す `executive` が含まれます。G1 は10万円で一致するので `ordinary`、G2 は入金が1円足りませんが、売上額が100万円なので `large` です。CSV を使う場合は `examples/settlement.json` を `examples/csv/config.json examples/csv/sales.csv examples/csv/payments.csv` に置き換えます。

| 行 ID | 売上額 | 照合結果 | 役員承認 |
| --- | --- | --- | --- |
| ordinary | 0〜999,999円 | 一致 | 不要 |
| discrepancy | 0〜999,999円 | 不一致 | 必要 |
| large | 1,000,000円以上 | 両方 | 必要 |

`rows` の各行に一意の `id`、両端を含む `from_yen` と `through_yen`、承認の要否 `executive` を指定します。`matched` は true が一致、false が不一致、省略または null は両方です。金額の上限は 18446744073709551615 円です。各金額と照合結果に対して、必ず1行だけが該当するようにします。同じ判定を返す行でも重複はエラーです。

`check-table` は Z3 で全金額と両方の照合結果を検査します。問題があれば次の項目を JSON で出力し、終了コード1を返します。Z3 が利用できない場合や検査が完了しない場合も失敗します。

- `issues` は抜けや重複のある金額区間です。`rows` が空なら抜け、複数の ID があれば重複です。
- `violations` は100万円以上で承認不要とする行ごとに、該当する最小金額と照合結果の例を示します。

`decide` は Rust だけで表全体の抜けと重複を検査し、問題があれば判定を出力しません。100万円以上の承認方針を検査するのは `check-table` です。`decide` は入力内の `rule` に代えて指定した決定表を使います。既存の `run`、`book show`、`diff-rule` は引き続き単一しきい値を使います。

Rust API では `facet_verify::check_table` と `Job::decide` を使います。同じ表を繰り返し評価する場合は `Table::compile` の結果を再利用できます。

## 決定表の変更で影響を受ける取引を調べる

[変更案](examples/proposed-table.json) は照合結果にかかわらず10万円以上で承認を求めます。現行表と変更案をこの順で渡します。

```sh
cargo run --locked -- check-table examples/proposed-table.json &&
  cargo run --locked -- diff-table examples/approval-table.json examples/proposed-table.json examples/settlement.json
```

- `changes` は取引の有無にかかわらず、承認要否が変わる金額帯を返します。この例では不一致の0〜99,999円で承認が不要になり、一致の100,000〜999,999円で必要になります。行の改名や分割だけでは差分は出ません。
- `affected` は入力のうち承認要否が変わる取引を、新旧の行 ID とともに返します。この例では B01 だけが `ordinary` から `review` に変わります。入力には `decide` と同じ CSV 形式も使えます。

台帳では指定した版の確定済み取引だけを判定・比較します。版を省略すると最新版を使います。どちらも台帳や保存済みの承認ルールを変更しません。

```sh
cargo run --locked -- book decide target/demo-book examples/approval-table.json 1
cargo run --locked -- book diff-table target/demo-book examples/approval-table.json examples/proposed-table.json 1
```

比較時は両方の表で抜けや重複を拒否します。100万円以上の承認方針に違反する変更案も比較できるため、採用前に `check-table` で検査してください。

## 承認ルールの変更で影響を受ける入金を調べる

[変更案](examples/proposed-rule.json) に `{"executive_at":1000001}` と指定し、現行の100万円から100万1円へしきい値を上げる例です。比較には Z3 を使います。

```sh
cargo run --locked -- diff-rule examples/proposed-rule.json examples/settlement.json
cargo run --locked -- diff-rule examples/proposed-rule.json examples/csv/config.json examples/csv/sales.csv examples/csv/payments.csv
```

どちらの入力でも、G2 の売上100万円だけが承認必須から不要に変わります。入金 B02 が1円不足していても、判定には集計後の売上額を使います。

- `current` と `proposed` は現行と提案のルールです。`changes` は判定が変わる金額帯を返します。`from_yen` と `through_yen` の両端を含みます。同じルールなら空配列です。
- `affected` は実際に判定が変わる行です。`before` と `after` は変更前後の役員承認の要否です。入金のない売上では `payment` が null になります。金額帯に該当する行がなければ `affected` は空です。

台帳では確定済みの入金だけを比較します。次の例は上で作成した台帳の版1を使います。版を省略すると最新版を読みます。結果には参照した `revision` が含まれます。

```sh
cargo run --locked -- book diff-rule target/demo-book examples/proposed-rule.json 1
```

比較は台帳やルールを更新しません。差分があっても正常終了します。Z3 は非負の64ビット整数の全域で、金額帯の内側の判定が報告どおりで、外側に違いがないことを検査します。検査が完了しなければ結果を出さずに失敗します。この検査は単一のしきい値モデルが対象です。100万円以上で承認必須という方針への適合は、適用したいルールを含む入力で `verify` を実行してください。

Rust からは `Job::diff_rule(proposed)` と `Book::diff_rule(proposed, revision)` を使えます。

## 入金照合の仕様

[入力例](examples/settlement.json) の金額はすべて円単位の非負整数です。上限は Rust の `u64::MAX` です。未知のフィールド、空白だけの ID やグループ名、同じ表での ID 重複はエラーになります。キーは前後の空白も含めて完全一致で比較します。

| 処理 | 契約 |
| --- | --- |
| facet-query | 全売上の ID を検査し、各明細の金額が `query.min_yen` 以上のものを残します。`group` ごとに合計し、オーバーフロー時は処理を中止します。 |
| facet-match | 売上集計と入金の両方に現れるキーと片方だけのキーを辞書順に出します。グループ内の売上 ID は入力順です。`run` と `report` の入金は各グループ最大1件です。両側が存在し、金額が等しいときだけ `matched` が真になります。欠けた側の金額は0、売上 ID は空配列、入金 ID は null です。 |
| facet-rules | 照合結果にかかわらず、集計後の売上額が `rule.executive_at` 以上なら `executive` が真になります。 |
| facet-report | 同じ判定結果を JSON と日本語の HTML 帳票で共有します。HTML では ID やキーをテキストとしてエスケープします。 |
| facet-verify | `verify` は売上額が100万円以上で承認を省略できる入力を Z3 で探します。反例があれば最小金額を表示し、エラー終了します。 |

`run` と `report` は不一致も正常な結果として返します。検証は明示的に実行します。`verify` は単一のしきい値ルールだけを検査します。Z3 が未導入、タイムアウト、応答不明の場合も失敗します。入力の照合や Rust 実装全体の証明は行いません。

## Quint と Tenkei で仕様を照合する

[Quint 仕様](specs/settlement.qnt) は売上2件と入金1件を持つ独立した5ケースを定義します。[ドライバー](examples/driver.rs) は入力だけを受け取り、公開 API の結果を返します。[Tenkei](https://github.com/bokuweb/tenkei) の Rust CLI で保存済み履歴と比較します。

```sh
cargo test --locked --workspace
export TENKEI=/path/to/tenkei/target/debug/tenkei
./scripts/conform.sh
./scripts/conform.sh suggestions
./scripts/conform.sh confirmation
./scripts/conform.sh book
./scripts/conform.sh history
./scripts/conform.sh audit
./scripts/conform.sh checkpoint
./scripts/conform.sh rule_diff
./scripts/conform.sh decision
./scripts/conform.sh table_diff
```

[候補探索の仕様](specs/suggestions.qnt) は売上3件の非空部分集合を列挙し、7ケースで候補の内容と順序を検査します。

[消し込みの仕様](specs/confirmation.qnt) は同じ台帳に9操作を適用します。各操作の結果、確定済み明細、未確定の入金と残りの候補を比較します。

[保存と取り消しの仕様](specs/book.qnt) は12操作の履歴です。[ドライバー](scripts/book_driver.py) は Python 3.10 以上で CLI を呼び出し、毎回別プロセスで台帳を読み直します。成功可否、版番号、確定した組み合わせ、候補がある入金 ID を照合します。

[履歴の仕様](specs/history.qnt) は12操作で、確定件数が同じ別の割り当てへの復元、古い版の拒否、復元済みの版からの再復元を検査します。最後に各版を読み直し、当時の出力と比較します。

[操作記録の仕様](specs/audit.qnt) は再送や拒否で記録が増えないことを検査します。ドライバーは新しい記録の時刻がコマンド実行中に収まることも確認します。[保管済み台帳との照合仕様](specs/checkpoint.qnt) は操作者、時刻、入力、割り当ての変更と履歴の欠落を検査します。

[承認ルールの差分仕様](specs/rule_diff.qnt) は同一条件、1円の差、承認範囲の拡大、該当行がない場合、台帳の版ごとの影響を検査します。

[決定表の仕様](specs/decision.qnt) は境界金額、照合結果、抜け、重複、承認方針への違反を検査し、適用された行 ID まで比較します。

[決定表の差分仕様](specs/table_diff.qnt) は改名、承認条件の緩和と厳格化、100万円ちょうどの例外、台帳の確定前・確定後・取消後を照合します。

仕様を変更したら Quint で履歴を再生成し、期待値の差分を確認してから照合を再実行します。

```sh
quint test specs/settlement.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/suggestions.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/confirmation.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/book.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/history.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/audit.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/checkpoint.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/rule_diff.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/decision.qnt --out-itf 'specs/{test}.itf.json'
quint test specs/table_diff.qnt --out-itf 'specs/{test}.itf.json'
```

この初版は照合キーを入力で指定します。グループをまたぐ探索、Excel や M 言語の取り込み、汎用決定表、PDF 出力は未対応です。
