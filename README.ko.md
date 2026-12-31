<p align="center">
  <a href="README.md">English</a> | <a href="README.zh-CN.md">简体中文</a> | <a href="README.ja.md">日本語</a> | <strong>한국어</strong>
</p>

# underhoods (`uh`)

GitHub 저장소를 수집·자동 분류하고 코딩 에이전트로 설계 결정을 분석합니다. 결과는 근거 링크가 포함된 지식 레코드로 저장되어 사람과 AI 에이전트 모두가 조회할 수 있습니다.

## 아키텍처

```mermaid
flowchart LR
    subgraph Collect["1. 수집 및 분류"]
        GH["GitHub 저장소"] --> ADD["uh add"]
        ADD --> REG["registry/ + repos/"]
    end

    subgraph Analyze["2. 분석 · 리뷰 · 통합"]
        REG --> RUN["uh analyze (-l low/medium/high/xhigh, -b)"]
        RUN --> AGT["Agent (Claude / Codex / Gemini / OpenCode / Pi)"]
        AGT --> CHK["코드 근거 검증 + 독립 리뷰"]
        CHK --> SYN["uh synthesize"]
        SYN --> KB["knowledge/ (project, problem, decision, pattern + Learn)"]
        KB --> VIEW["views/ (comparison, learn, patterns) + index.json"]
    end

    subgraph Consume["3. 어디서나 활용"]
        VIEW --> CLI["CLI (uh search / show / learn / guide --json)"]
        VIEW --> SKL["크로스 에이전트 Skill (~/.agents/skills/underhoods)"]
        VIEW --> MCP["읽기 전용 MCP (uh mcp)"]
    end
```

## 사용 사례

1. **설계 전 트레이드오프 조사**: `uh search "checkpoint resume" --json` → `uh learn <id>` → `uh show <decision>`으로 근거와 한계 확인.
2. **백그라운드 분석**: `uh agent use pi` 후 `uh add owner/repo --analyze -l high -b`, `uh jobs logs <id> -f`로 실시간 로그 확인.
3. **여러 프로젝트 비교 및 합의 도출**: `uh analyze a b c --problem state-persistence -j 3 --synthesize`.
4. **모든 에이전트에 지식 공유**: `uh setup`(Skill 배포) 및 선택적 `uh mcp --install`(읽기 전용 MCP).

## 설치 및 업데이트

GitHub Releases (`latest`)에서 사전 빌드된 바이너리를 `~/.local/bin/uh`에 설치하며 `~/.local/bin/underhoods -> uh` 심볼릭 링크를 함께 생성합니다. **같은 명령어를 다시 실행하면 데이터를 보존한 채 최신 버전으로 업데이트됩니다.**

```bash
curl -fsSL https://raw.githubusercontent.com/efwfe/underhoods/main/scripts/install.sh | sh
```

Homebrew로 설치:

```bash
brew install efwfe/tap/underhoods
uh setup
```

주요 옵션:

```bash
./scripts/install.sh --prefix /usr/local  # 설치 경로 지정
./scripts/install.sh --version v0.2.0     # 특정 버전 설치
./scripts/install.sh --from-source        # 소스에서 빌드 (Rust 필요)
uh setup --mcp                            # 감지된 에이전트에 읽기 전용 MCP 설정 추가
uh setup --agent auto                     # 설치된 에이전트 CLI를 자동 감지해 config.yaml 구성
uh doctor --json                          # 바이너리, 데이터 폴더, Skill, MCP 상태 진단
```

## 빠른 시작

```bash
uh add https://github.com/owner/repo         # 수집 및 자동 분류
uh analyze repo                              # 설계 분석 및 독립 리뷰
uh add owner/repo --analyze                  # 수집과 분석을 한 번에 실행
uh synthesize --pending                      # 중복 패턴 병합 및 설명 갱신

uh list --domain ai-agent                    # 도메인별 조회
uh domains --json                            # 도메인별 프로젝트 수
uh search "checkpoint resume" --json         # 키워드 검색
uh show repo                                 # 상세 레코드 보기
uh guide --json                              # 에이전트용 자동 탐색 가이드
uh install-skill                             # 크로스 에이전트 Skill 배포
uh mcp                                       # 읽기 전용 stdio MCP 서버 실행
```

## 모든 에이전트에서 활용하기

- **CLI 자동 탐색**: 셸 실행이 가능한 에이전트는 `uh guide --json`으로 진입점을 파악하고 `search` / `show` / `list` / `domains` / `check`의 `--json` 출력을 사용할 수 있습니다.
- **크로스 에이전트 Skill**: `~/.agents/skills/underhoods/SKILL.md`를 단일 원본(SSOT)으로 삼아 감지된 에이전트(Claude Code, Codex, Cursor, Gemini CLI, OpenCode, Windsurf, Pi)에 심볼릭 링크합니다.
- **읽기 전용 MCP 서버**: `uh mcp`는 `uh_search`, `uh_show`, `uh_list`, `uh_domains`, `uh_guide` 도구와 `uh://` 리소스를 제공합니다. `uh mcp --install`로 기존 설정을 `.bak` 백업 후 안전하게 병합합니다.

## 제거

```bash
uh install-skill --uninstall --target all   # 설치된 Skill 및 심볼릭 링크 제거
rm -f ~/.local/bin/uh ~/.local/bin/underhoods
```

`uh mcp --install` 또는 `uh setup --mcp`를 실행했다면 해당 에이전트 설정 파일에서 `underhoods` 항목(`~/.codex/config.toml`은 `[mcp_servers.underhoods]`)을 삭제하세요. 로컬 데이터까지 삭제하려면 `rm -rf ~/.underhoods`를 실행합니다.

데이터 경로는 `~/.underhoods`(기존 `~/.unders` 존재 시 자동 호환, `UNDERHOODS_HOME`으로 재정의 가능)입니다. 자세한 내용은 [English](README.md) / [简体中文](README.zh-CN.md) 및 [`protocol/SPEC.md`](protocol/SPEC.md)를 참고하세요.
