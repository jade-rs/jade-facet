# 承認決定表を台帳に保存して復元する

10万円の入金を2件確定し、承認決定表を切り替えて判定の変化を確認します。リポジトリのルートで、同じシェルを使って実行してください。新しい決定表の保存には `PATH` 上の Z3 が必要です。

## 1. しきい値で判定する

```sh
cargo build --locked --bin jade-facet
facet=target/debug/jade-facet
dir=$(mktemp -d)
"$facet" book init "$dir" examples/confirmation.json
"$facet" book confirm "$dir" 0 examples/choices.json --actor 田中
```

版1では [入力のしきい値](../examples/confirmation.json) が10万円です。B01 と B02 はどちらも `executive: true` になります。

## 2. 表を検証して保存する

```sh
"$facet" book set-table "$dir" 1 examples/approval-table.json --actor 田中
"$facet" book show "$dir"
```

版2では [決定表](../examples/approval-table.json) の `ordinary` が両方の入金に適用され、`executive` は `false` になります。`table` に保存した表が表示されます。元のファイルを編集しても、台帳の表は変わりません。

`set-table` は全金額と照合結果について、該当する行が必ず1つあり、100万円以上で役員承認が必要なことを検証します。検証に失敗すると台帳は変わりません。`"$facet" check-table examples/approval-table.json` で問題のある行や金額を確認できます。

## 3. 変更案の影響を確認してから切り替える

```sh
"$facet" book diff-table "$dir" examples/approval-table.json examples/proposed-table.json 2
"$facet" book set-table "$dir" 2 examples/proposed-table.json --actor 佐藤
"$facet" book history "$dir"
```

`affected` に B01 と B02 が表示されます。版3では再び両方とも役員承認が必要です。履歴の `action` が `policy` の行で、変更後の表と操作者を確認できます。

同じ表を現在の版番号で再送しても版は進みません。行 ID や行の順序を変えると別の表になります。古い版番号での更新は拒否されます。

## 4. 確定内容と承認ルールを一緒に戻す

```sh
"$facet" book show "$dir" 2
"$facet" book restore "$dir" 3 2 --actor 佐藤
"$facet" book restore "$dir" 4 1 --actor 佐藤
```

版4では版2の表に戻り、版5では版1のしきい値に戻ります。復元元で確定していなかった入金は、復元後も未確定になります。過去の版の参照と復元には Z3 は不要です。
