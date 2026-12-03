# Walkthrough video: `make walkthrough` (needs vhs, ttyd, ffmpeg). Output: docs/walkthrough.mp4
# Captions are the `#` lines typed on screen.
Output docs/walkthrough.mp4
Require prompt-cache-lint
Require jq

Set Shell bash
Set FontSize 17
Set Width 1280
Set Height 720
Set Padding 24
Set Theme { "name": "Ink", "background": "#0a0a0a", "foreground": "#f5f5f5", "cursor": "#f5f5f5", "selection": "#3a3a3a", "black": "#141414", "brightBlack": "#757575", "red": "#9a9a9a", "brightRed": "#bdbdbd", "green": "#ffffff", "brightGreen": "#ffffff", "yellow": "#d0d0d0", "brightYellow": "#e0e0e0", "blue": "#bdbdbd", "brightBlue": "#d0d0d0", "magenta": "#bdbdbd", "brightMagenta": "#d0d0d0", "cyan": "#bdbdbd", "brightCyan": "#d0d0d0", "white": "#f5f5f5", "brightWhite": "#ffffff" }
Set TypingSpeed 30ms

Hide
Type "export PS1='$ ' && clear"
Enter
Show

Type "# Thrift lints recorded LLM requests for prompt-cache breakers, offline."
Enter
Sleep 2s
Type "# Input: JSON or JSON Lines request logs, or recorded tapes. Here are the fixtures:"
Enter
Type "ls fixtures/clean fixtures/broken"
Enter
Sleep 5s

Type "clear"
Enter
Type "# 1. A clean set: one growing conversation, stable system prompt. Exit code 0."
Enter
Type "prompt-cache-lint fixtures/clean; echo exit=$?"
Enter
Sleep 5s

Type "clear"
Enter
Type "# 2. Tools sent in a different order. Tools render first, so the whole cache is lost."
Enter
Type "prompt-cache-lint fixtures/broken/tool-order.jsonl"
Enter
Sleep 9s

Type "clear"
Enter
Type "# 3. A timestamp at the top of the system prompt: the exact changed bytes, and the cost."
Enter
Type "prompt-cache-lint fixtures/broken/volatile-early.jsonl"
Enter
Sleep 9s

Type "clear"
Enter
Type "# 4. An edited system prompt, and a session id before a cache breakpoint."
Enter
Type "prompt-cache-lint fixtures/broken/system-changed.jsonl fixtures/broken/breakpoint-after-volatile.jsonl"
Enter
Sleep 11s

Type "clear"
Enter
Type "# 5. JSON for scripts: every finding carries its lost tokens and estimated spend."
Enter
Type "prompt-cache-lint fixtures/broken --format json | jq '.findings[] | {rule, severity, lost_tokens, wasted_usd}'"
Enter
Sleep 9s

Type "clear"
Enter
Type "# 6. In CI the exit code decides: 1 on errors, 0 with --fail-on never."
Enter
Type "prompt-cache-lint fixtures/broken > /dev/null; echo exit=$?"
Enter
Sleep 2s
Type "prompt-cache-lint fixtures/broken --fail-on never > /dev/null; echo exit=$?"
Enter
Sleep 4s

Type "clear"
Enter
Type "# 7. Prices come from a dated table in the repo. Bring your own with --prices."
Enter
Type "jq '{version, source, first: .models[0]}' prices/2026-12-02.json"
Enter
Sleep 7s

Type "clear"
Enter
Type "# 8. The GitHub Action runs the same binary on every pull request:"
Enter
Type "sed -n '/^inputs:/,/^runs:/p' action.yml"
Enter
Sleep 8s
Type "# Find what breaks your prompt cache, offline, in CI, and put a price on it."
Enter
Sleep 3s
