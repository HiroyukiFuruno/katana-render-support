# katana-render-support

KatanAのレンダラーが使うファイル読み込み、描画結果、テーマ、検証補助の共通実装です。
KRR v0.4.26 のコミット `e48463b05508d2562193407d2147633b5e546f5c` を移植元とし、
子プロセス、リソース読み込み、共通テスト補助は `805d199265c015b515af11f3e5db640a59203d04` と照合しています。

通常ファイルの同一性確認、SHA-256、UTF-8とバイナリの保持、Mokaキャッシュ、
macOSのフォント読み込み、SVGのメタデータ、キャッシュ用fingerprint、配色、既存の `DiagramResult` を扱います。
`katana-render-contract` の描画型を使います。各レンダラーがランタイムの版とchecksumを選択します。

`ResourceBytes`、`ResourceSnapshot`、macOSの`FontSnapshot`を候補APIへ接続するため、元のcrate内可視性だけをpublicへ広げています。
output/fingerprintの `CARGO_PKG_VERSION` と `runtime-bundles.sha256` は compile-time 参照せず、必須引数として利用側から注入します。
旧testはKRR v0.4.26、同時点のruntime bundle checksum、Mermaid/PlantUMLの既存runtime値を注入します。

逐語移植した主な元ファイルは、`renderer/output.rs`、`renderer/fingerprint.rs`、`renderer/metadata.rs`、
`renderer/output_tests.rs`、`markdown/color_preset/`、`markdown/types.rs` の`DiagramResult`です。

元blob照合（KRR `e48463b05508d2562193407d2147633b5e546f5c`）:

| 元ファイル | 候補ファイル | 元blob SHA-256 |
| --- | --- | --- |
| `src/renderer/output.rs` | `src/output.rs` | `e0a3a3e8ddbcd4c842db4b4d35488369f5cf33a6d3ffdb57b791f5dd670f1398` |
| `src/renderer/fingerprint.rs` | `src/fingerprint.rs` | `f5c07ba4829f3f9ed94f7dd4a785e90b3747c36b70c10d7f21e343b326dc957d` |
| `src/renderer/metadata.rs` | `src/metadata.rs` | `887bd84ce0148a7c66a3386f2a21c43f0b0b2416623204015e90d19c6ca37821` |
| `src/renderer/output_tests.rs` | `src/output_tests.rs` | `3cf2b5958fe6732ef1fe7d437642a884ddd1624a5c18a7c4278898d420a6a95f` |
| `src/markdown/color_preset/mod.rs` | `src/color_preset/mod.rs` | `723d1ad4fc363f04e8fcc8e10cf6d0f597e6f74aa8f0404d4f476b6934ceed96` |
| `src/markdown/color_preset/types.rs` | `src/color_preset/types.rs` | `aee56046b331419911a74639b52b61a6dad20fd87af8387c3d46241238d15b8e` |
| `src/markdown/color_preset/dark.rs` | `src/color_preset/dark.rs` | `acaeb0687453c8fb532dd1b491db025443e08c362b57de72cd3fb659661af5d8` |
| `src/markdown/color_preset/light.rs` | `src/color_preset/light.rs` | `1d53602f7a222d79df899364747697306ae4107afe729b987efca0e40c551312` |
| `src/markdown/types.rs` (`DiagramResult`) | `src/legacy.rs` | `f87360ee7091d219e1d7b2acd9732f1465cff367eb8840d5de2e1ddaeb75d8c9` |

`test-support` featureは、各レンダラーの既存検査で使う資産の不変性、分離した子プロセス、
診断ファイル、フォルダと環境変数の操作を提供します。Linux x64、Windows x64、macOS arm64で
整形、Clippy、テストを実行します。

色の解析では、2バイト単位で切り出す前にASCIIを確認します。マルチバイト文字を含む6バイトの
入力でpanicしていたケースを、無効入力として扱う回帰テストに追加しました。

契約クレートの初回公開までは、契約repoの検証済みコミットを固定してソースを検証します。
