# Charmbracelet VHS tape for recording the portonf README demo GIF.
# Install VHS: brew install vhs
# Run:         vhs assets/demo.tape

Output assets/demo.gif

Set Shell "zsh"
Set FontSize 14
Set Width 1200
Set Height 680
Set Padding 20
Set Theme "Catppuccin Mocha"
Set TypingSpeed 60ms

Type "portonf"
Enter
Sleep 2s

# Navigate down through active ports
Down
Sleep 700ms
Down
Sleep 700ms

# Cycle sort column (Port -> RAM)
Type "S"
Sleep 1.2s

# Live search filter
Type "/"
Sleep 400ms
Type "3000"
Sleep 1.2s
Escape
Sleep 800ms

# Toggle system ports on and off
Type "s"
Sleep 1.2s
Type "s"
Sleep 800ms

# Cycle accent theme
Type "t"
Sleep 1s
Type "t"
Sleep 1s

# Open help modal briefly
Type "?"
Sleep 1.4s
Escape
Sleep 600ms

# Quit cleanly
Type "q"
Sleep 500ms
