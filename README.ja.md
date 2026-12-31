<p align="center">
  <a href="README.md">English</a> | <a href="README.zh-CN.md">简体中文</a> | <strong>日本語</strong> | <a href="README.ko.md">한국어</a>
</p>

# underhoods (`uh`)

GitHub リポジトリを収集・自動分類し、コーディングエージェントで設計判断を分析します。分析結果は根拠付きの知識レコードとして保存され、人間にも AI エージェントにも検索・参照できます。

## アーキテクチャ

```mermaid
flowchart LR
    subgraph Collect["1. 収集と分類"]
        GH["GitHub リポジトリ"] --> ADD["uh add"]
        ADD --> REG["registry/ + repos/"]
    end

    subgraph Analyze["2. 分析・レビュー・統合"]
        REG --> RUN["uh analyze (-l low/medium/high/xhigh, -b)"]
        RUN --> AGT["Agent (Claude / Codex / Gemini / OpenCode / Pi)"]
        AGT --> CHK["コード根拠検証 + 独立レビュー"]
        CHK --> SYN["uh synthesize"]
        SYN --> KB["knowledge/ (project, problem, decision, pattern + Learn)"]
        KB --> VIEW["views/ (comparison, learn, patterns) + index.json"]
    end

    subgraph Consume["3. あらゆる環境で利用"]
        VIEW --> CLI["CLI (uh search / show / learn / guide --json)"]
        VIEW --> SKL["クロスエージェント Skill (~/.agents/skills/underhoods)"]
        VIEW --> MCP["読み取り専用 MCP (uh mcp)"]
    end
```

## ユースケース

1. **設計前のトレードオフ調査**：`uh search "checkpoint resume" --json` → `uh learn <id>` → `uh show <decision>` で根拠と制約を確認。
2. **バックグラウンド分析**：`uh agent use pi` の後、`uh add owner/repo --analyze -l high -b`、`uh jobs logs <id> -f` で進捗確認。
3. **複数プロジェクトの横断比較**：`uh analyze a b c --problem state-persistence -j 3 --synthesize`。
4. **全エージェントへ共有**：`uh setup`（Skill 配布）と任意の `uh mcp --install`（読み取り専用 MCP）。

## インストールと更新

GitHub Releases (`latest`) から事前ビルド済みバイナリを `~/.local/bin/uh` にインストールします（エイリアス `~/.local/bin/underhoods -> uh` も作成）。**同じコマンドを再実行するだけで最新版に更新**でき、既存データは上書きされません。

```bash
curl -fsSL https://raw.githubusercontent.com/efwfe/underhoods/main/scripts/install.sh | sh
```

Homebrew でのインストール：

```bash
brew install efwfe/tap/underhoods
uh setup
```

主なオプション：

```bash
./scripts/install.sh --prefix /usr/local  # インストール先の指定
./scripts/install.sh --version v0.2.0     # バージョン指定
./scripts/install.sh --from-source        # ソースからビルド（Rust が必要）
uh setup --mcp                            # 検出したエージェントに読み取り専用 MCP を設定
uh setup --agent auto                     # 利用可能なエージェント CLI を検出して config.yaml に反映
uh doctor --json                          # バイナリ・データディレクトリ・Skill・MCP の診断
```

## クイックスタート

```bash
uh add https://github.com/owner/repo         # 収集と自動分類
uh analyze repo                              # 設計分析と独立レビュー
uh add owner/repo --analyze                  # 収集と分析を同時に実行
uh synthesize --pending                      # 重複パターンの統合と説明の更新

uh list --domain ai-agent                    # ドメイン別一覧
uh domains --json                            # ドメインごとの件数
uh search "checkpoint resume" --json         # キーワード検索
uh show repo                                 # レコード詳細を表示
uh guide --json                              # エージェント向け自己発見ガイド
uh install-skill                             # クロスエージェント Skill の配布
uh mcp                                       # 読み取り専用 stdio MCP サーバー起動
```

## あらゆるエージェントからの利用

- **CLI 自己発見**：シェル実行可能なエージェントは `uh guide --json` を実行し、`search` / `show` / `list` / `domains` / `check` の `--json` 出力を利用できます。
- **クロスエージェント Skill**：`~/.agents/skills/underhoods/SKILL.md` を SSOT とし、検出したエージェント（Claude Code、Codex、Cursor、Gemini CLI、OpenCode、Windsurf、Pi）へシンボリックリンクします。
- **読み取り専用 MCP Server**：`uh mcp` は `uh_search` / `uh_show` / `uh_list` / `uh_domains` / `uh_guide` ツールと `uh://` リソースを提供します。`uh mcp --install` で既存設定をバックアップしたうえでマージできます。

## アンインストール

```bash
uh install-skill --uninstall --target all   # Skill とシンボリックリンクを削除
rm -f ~/.local/bin/uh ~/.local/bin/underhoods
```

`uh mcp --install` または `uh setup --mcp` を実行した場合は、該当エージェントの設定ファイルから `underhoods` エントリ（`~/.codex/config.toml` は `[mcp_servers.underhoods]`）を削除してください。ローカルデータも削除する場合は `rm -rf ~/.underhoods` を実行します。

データ保存先は `~/.underhoods`（既存の `~/.unders` があれば自動互換、`UNDERHOODS_HOME` で変更可能）です。詳細は [English](README.md) / [简体中文](README.zh-CN.md) および [`protocol/SPEC.md`](protocol/SPEC.md) を参照してください。
