# Change Map: Custom themes

## Planned — 2026-12-13, at task creation
_Predicted from mission 1. Not edited afterwards; drift is measured against it._

```
Theme catalog (core)      [CHANGED]    M1
                          + theme_create_from_current · themes_open_folder
                          + user Theme files · validation problems · last good version · missing state
                          └ will use   Core bridge (core) · Settings (core)
                          → loads, validates and watches the themes folder, and republishes the
                            resolved Themes to every Window on each save
        │
Rail window shell         [CHANGED]    M1
                          └ will use   Core bridge (UI)
                          → Settings panel lists user Themes, shows their problems, and gets the
                            New Theme from current / Open Themes folder buttons
        │
Core bridge (core)        [TOUCHED]    M1
                          → registers the two new commands
        │
App runtime               [TOUCHED]    M1
                          → registers tauri-plugin-opener

also planned: Cargo deps (notify-debouncer-full, notify, csscolorparser, fontdb, tauri-plugin-opener) · generated bindings.ts
```
