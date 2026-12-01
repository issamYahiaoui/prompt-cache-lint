# Short README demo: `make demo` (needs vhs, ttyd, ffmpeg). Output: assets/demo.gif, assets/demo.png
Output assets/demo.gif
Require prompt-cache-lint

Set Shell bash
Set FontSize 15
Set Width 1200
Set Height 640
Set Padding 20
Set Theme "Catppuccin Mocha"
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
