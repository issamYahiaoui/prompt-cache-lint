# Short README demo: `make demo` (needs vhs, ttyd, ffmpeg). Output: assets/demo.gif, assets/demo.png
Output assets/demo.gif
Require prompt-cache-lint

Set Shell bash
Set FontSize 15
Set Width 1200
Set Height 640
Set Padding 20
Set Theme { "name": "Ink", "background": "#0a0a0a", "foreground": "#f5f5f5", "cursor": "#f5f5f5", "selection": "#3a3a3a", "black": "#141414", "brightBlack": "#757575", "red": "#9a9a9a", "brightRed": "#bdbdbd", "green": "#ffffff", "brightGreen": "#ffffff", "yellow": "#d0d0d0", "brightYellow": "#e0e0e0", "blue": "#bdbdbd", "brightBlue": "#d0d0d0", "magenta": "#bdbdbd", "brightMagenta": "#d0d0d0", "cyan": "#bdbdbd", "brightCyan": "#d0d0d0", "white": "#f5f5f5", "brightWhite": "#ffffff" }
Set TypingSpeed 35ms

Hide
Type "export PS1='$ ' && clear"
Enter
Show

Type "prompt-cache-lint fixtures/clean"
Enter
Sleep 2.5s
Type "clear && prompt-cache-lint fixtures/broken/tool-order.jsonl fixtures/broken/volatile-early.jsonl"
Enter
Sleep 7s
Screenshot assets/demo.png
Type "echo exit=$?"
Enter
Sleep 2.5s
