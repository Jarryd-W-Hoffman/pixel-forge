# In the browser

Pixel Forge also runs in a web browser: the same editor, compiled to WebAssembly, with nothing to install. It suits a quick sketch on a borrowed computer, a Chromebook, or showing someone the editor before they download it.

![Pixel Forge in Chrome, with the demo potion open: the same tools, panels and timeline as the desktop app.](images/browser.png)

## Open it

- **Your own copy:** download `pixel-forge-<version>-web.zip` from a [release](https://github.com/Jarryd-W-Hoffman/pixel-forge/releases), unzip it, and serve the folder from any web server. The files are static, and relative links mean it works from any folder:

  ```sh
  cd pixel-forge-web && python3 -m http.server 8000     # then open http://localhost:8000
  ```

  Opening `index.html` straight from disk doesn't work: browsers only load WebAssembly from a server.
- **Add `?demo`** to the address to start with the demo sprite.

It's tested in Chrome, and needs a browser with WebGL 2 and WebAssembly: current Chrome, Edge, Firefox and Safari all have both. The first visit downloads about 8 MB, or 3 MB from a server that compresses it (as GitHub Pages does). After that the browser caches it.

## What's different

Everything about drawing is the same: tools, layers, animation, tilemaps, scripts, undo, shortcuts and preferences. Files are what change, because a web page can't read or write your disk freely:

| | Desktop | Browser |
| --- | --- | --- |
| **Open** | A file dialog | The browser's file picker. Pick a `.pxf`, `.aseprite`, PNG or GIF |
| **Save** | Writes to the file | **Downloads** `name.pxf` (packed, or text if Preferences → New projects says so). Save again for a newer copy |
| **Export** | Saves where you choose | **Downloads** the PNG, GIF, or sheet (and its JSON) |
| **Palettes and scripts** | From files | From the file picker. Saving a palette downloads `palette.gpl`. Scripts you save in the script editor are kept in the browser and listed in the Scripts menu |
| **Preferences and shortcuts** | A settings file | The browser's storage for the site |
| **Autosave and recovery** | Files in your data folder | The browser's storage, so it survives closing the tab and reloading |
| **Leaving with unsaved work** | The Unsaved changes dialog | The browser asks "Leave site?" |

Some features need the computer's file system, so they're desktop only:

- **Open recent**, and **Import sprite sheet** (it can read the sheet's JSON beside the image)
- **Save as text** for a saved file, and **Sync to game** (both write into folders)
- **Export tilemap**, which writes several files together
- **Download from Lospec**, the **scripts folder**, and the command line

## How it works

```mermaid
flowchart LR
    subgraph Both["The same Rust code"]
        A["App: tools, canvas,<br/>layers, history…"]
    end
    A -->|desktop| D["platform.rs: files, dialogs,<br/>settings folder"]
    A -->|browser| W["platform.rs: file picker, downloads,<br/>localStorage"]
```

All the code is shared, apart from a small `platform` module with a desktop and a browser version of each:

```text
pick a file:
    desktop: dialog → path → read the file → open it
    browser: file picker (later, once chosen) → contents → open them

save a file:
    desktop: write bytes to the path
    browser: bytes → Blob → a download link, clicked

store a setting or an autosave at "config/settings.json":
    desktop: the file ~/.config/pixel-forge/settings.json
    browser: localStorage["pixel-forge/config/settings.json"] = "<time> <base64 bytes>"
```

The browser keeps around 5 MB of storage per site. That's plenty for settings and for autosaves of normal sprites. If a very large canvas doesn't fit, you'll see **Autosave failed: the browser's storage for this site is full**. Download it with **Save** to keep it.

## Build it yourself

The browser build uses [trunk](https://trunkrs.dev):

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked        # or a prebuilt binary from its releases
trunk serve                         # http://localhost:8094, rebuilt on change
trunk build --release               # the site, in dist/
```

CI builds it on every pull request (and runs clippy for `wasm32`), so the browser build can't quietly break. Each release attaches the zip. The `Web` workflow can publish `main` to GitHub Pages: set Pages' source to **GitHub Actions**, and add the repository variable `PUBLISH_WEB` = `true`.
