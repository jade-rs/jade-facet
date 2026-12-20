# Jade Facet

Facet は売上と入金のデータを整え、照合・消込、役員承認の要否の判定、帳票出力までをこの端末で試せるアプリです。ブラウザで使う Studio と CLI が同じ Rust の処理を呼び出します。

## Studio を開く

Mac では [Facet.command](Facet.command) をダブルクリックします。ソースから起動するときは Rust 2024 対応の現在の安定版 Rust と Cargo が必要です。承認ルールの検証・適用、割当の検証、全テストには PATH 上の `z3` が必要です。

```sh
cargo run --locked -- studio --open
```

初回に売上13件・入金8件のサンプルが開きます。左下の「操作者を設定」で、以後の操作に名前を残せます。⌘K または Ctrl+K で画面、台帳、取引先、ID を検索できます。[操作ガイド](docs/studio.md) に最初の一巡とファイルの保存方法をまとめています。

| 画面 | まず試すこと |
| --- | --- |
| データ準備 | 「変換例を試す」で全角金額の変換、ピボット、集計、結合など[12手順](docs/transform.md)の途中結果を確認します。 |
| 入金照合 | B01 は2件の売上で10万円に一致します。B03 は2候補から選べます。[割当を検証](docs/allocation.md)で重複や金額違いを確認できます。 |
| グループ集計 | 取引先別に双方を合計します。不一致を選び、北辰工業の1円不足を確認します。 |
| 承認ルール | [決定表](docs/policy.md)を編集し、抜け・重複・100万円以上の承認漏れと変更の影響を Z3 で検証します。 |
| 帳票出力 | [表示列や絞り込みを設定](docs/layout.md)し、Excel・CSV・HTML に保存します。PDF はブラウザの印刷画面で保存できます。 |
| 変更履歴 | 版ごとの消込と決定表を参照し、過去の内容を新しい版として復元します。 |
| 台帳管理 | サンプルの複製、入力用 Excel の保存、バックアップ・照合・別台帳への復元ができます。 |

Studio は `127.0.0.1` の空きポートで起動します。ターミナルに URL が表示されます。終了は Control+C です。既定の保存先は `facet-data/` です。台帳・元データ・バックアップは平文です。使用するフォルダは `studio DIR --port 7788 --open` のように指定できます。

「新規台帳」から [CSV・Excel・SQLite](docs/formats.md) を取り込めます。入力前の表と変換手順、決定表、帳票の設定は JSON に保存して再利用できます。承認の要否を判定し、実際の承認依頼や署名は扱いません。

### Mac 用 ZIP を作る

macOS で Xcode Command Line Tools、Rust、Python 3、Homebrew の Z3 が使える場合は `python3 scripts/package_macos.py` でこの Mac と同じ CPU 向けの ZIP を作れます。`dist/` にできた ZIP を展開して `Facet.command` を開きます。Studio と検証用の Z3、サンプル、ガイドを同梱します。台帳は含めません。配布用の署名・公証は行いません。

## CLI で試す

```sh
cargo run --locked -- --help
cargo run --locked -- transform examples/transform.json examples/sources.json
cargo run --locked -- balances examples/studio.json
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

`restore DIR 現在の版 復元元の版` は台帳全体の確定内容と、その版に適用されていた決定表を復元します。例では B01 と B02 が確定した状態を版3として保存し、版2も引き続き参照できます。復元元が現在と同じ内容なら版は進みません。現在の版が古い場合や復元元が存在しない場合は更新を拒否します。

旧形式の台帳は、保存されている版から履歴を開始します。それ以前の版は復元できません。履歴は台帳と同じファイルに保存するため、版数と確定件数に応じて容量が増えます。ファイルを失うと履歴も失われます。

Rust API では `Book::history`、`Book::at`、`Book::restore` を使います。

## 操作者を記録し、保管済みの台帳と照合する

`book confirm`、`book cancel`、`book restore`、`book set-table` の末尾に `--actor 名前` を指定できます。空白だけの名前や制御文字を含む名前は拒否します。CLI は版が進んだときだけ、履歴の `audit` に次の値を保存します。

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

`decide` は Rust だけで表全体の抜けと重複を検査し、問題があれば判定を出力しません。`decide` は入力内の `rule` に代えて指定した決定表を使います。`run` と `diff-rule` は単一しきい値を使います。

`book set-table DIR REV TABLE.json` は Z3 で100万円以上の承認方針も検査し、合格した表を台帳に保存します。`book show` はその版の決定表を使います。決定表を適用済みの版では `book diff-table` で比較します。

```sh
cargo run --locked -- check-allocations examples/choices.json examples/confirmation.json
cargo run --locked -- book init target/policy-book examples/confirmation.json
cargo run --locked -- book set-table target/policy-book 0 examples/approval-table.json --actor 田中
cargo run --locked -- book show target/policy-book
```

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

[Quint 仕様](specs/)が操作と期待結果を記述し、[Tenkei](https://github.com/bokuweb/tenkei) が同じ操作を Rust API・CLI・Studio に渡して結果を比較します。ドライバーには操作だけが渡ります。履歴の再生には Rust、Z3、Python 3.10 以上、Node.js と Tenkei のネイティブ CLI を使います。ITF の再生成には Quint 0.33.1 を使用しました。

```sh
cargo test --locked --workspace
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
export TENKEI=/path/to/tenkei/target/debug/tenkei
./scripts/conform.sh studio
./scripts/conform.sh all
python3 scripts/check_specs.py --output target/tenkei-reports
```

`TENKEI` を省略すると PATH 上の `tenkei` を使います。`check_specs.py` は全仕様を一時フォルダで再生成し、追跡中の ITF の変数と状態に一致したときだけ実装と照合します。過去の確認済みレポートがある場合は別ディレクトリで `TENKEI_BASE=path/to/previous python3 scripts/check_specs.py --output target/tenkei-reports` を実行します。同名の仕様について履歴・状態・遷移の欠落も検査します。

| 検証対象 | 仕様と観測点 |
| --- | --- |
| データ準備 | [transform](specs/transform.qnt) で表の内容と列順、[recipe](specs/recipe.qnt) で円表記の変換と再集計、[interchange](specs/interchange.qnt) で SQLite から Excel を経て再度取り込んだときの ID と金額を照合します。 |
| 連携ファイルの更新 | [refresh](specs/refresh.qnt) でファイル内の複数シートの同時更新と、列の変更・権限切れ・シート欠落の際に更新前の表を保つことを確認します。 |
| 入金一覧の操作 | [selection](specs/selection.qnt) で検索、絞り込み、候補選択、ページをまたぐ移動を行い、表示中の入金と候補をブラウザと同じモジュールで照合します。 |
| 照合・消込 | [settlement](specs/settlement.qnt)、[balances](specs/balances.qnt)、[suggestions](specs/suggestions.qnt)、[confirmation](specs/confirmation.qnt)、[allocation](specs/allocation.qnt) で合計、候補の内容と順序、重複、確定後に残る候補を検査します。 |
| 保存・復元 | [book](specs/book.qnt)、[history](specs/history.qnt)、[audit](specs/audit.qnt)、[checkpoint](specs/checkpoint.qnt) で再送・取消・過去版・操作者・バックアップ照合を検査します。 |
| 承認ルール | [decision](specs/decision.qnt)、[rule_diff](specs/rule_diff.qnt)、[table_diff](specs/table_diff.qnt)、[policy](specs/policy.qnt) で境界、違反、影響先、適用後の復元を検査します。 |
| 帳票と一連の操作 | [layout](specs/layout.qnt) で列、フィルター、合計を照合します。[studio](specs/studio.qnt) は実サーバーを再起動し、ダウンロードした CSV でも承認判定を確認します。 |

### 同じ台帳への同時確定

[concurrency](specs/concurrency.qnt) は同じ入金に対して、競合する2つの確定、再送、取消、古い版での操作を扱います。次の3つの検査は対象範囲が異なります。

```sh
./scripts/conform.sh concurrency
python3 scripts/check_concurrency.py > target/orders.json
"$TENKEI" verify specs/concurrency.qnt --invariant safe --max-steps 6 --timeout-ms 180000
```

- `conform.sh concurrency` は保存済みの12段階を HTTP で再生し、確定した候補と操作者の対応、履歴数、再送・拒否時のファイル内容を検査します。
- `check_concurrency.py` は4種類の操作から長さ3の全64通りを生成し、毎回独立した台帳で再生します。同時要求のどちらが先に処理されても、応答と保存内容が一致することを調べます。OS のスケジューリングを全列挙する検査ではありません。
- `tenkei verify` は Quint と Apalache、Java が必要です。6操作を上限に、モデルでの版と履歴数の一致、二重確定の禁止、古い版の拒否などを検査します。Rust 実装の検証範囲は実際に照合した履歴です。

### ブラウザから検証する

Node.js と Playwright の Chromium を使います。以下は作業用フォルダに依存関係を置く例です。

```sh
cargo build --locked --bin jade-facet
npm install --prefix target/browser playwright
target/browser/node_modules/.bin/playwright install chromium
NODE_PATH="$PWD/target/browser/node_modules" node scripts/studio_smoke.cjs "${CARGO_TARGET_DIR:-target}/debug/jade-facet"
```

既存の Chrome を使う場合は実行ファイルを `PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH` に設定できます。[ブラウザテスト](scripts/studio_smoke.cjs) は一時台帳で複数画面の競合、決定表の検証、帳票のファイル内容、バックアップの復元、CSV・Excel・SQLite の取り込みを確認します。キーボード移動、検索、配色の切り替え、ファイルのドロップ、モバイル幅の詳細画面も対象です。
