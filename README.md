# 🔥 SlideFlare

**From one prompt to a polished presentation. No design skills required.**

[![License](https://img.shields.io/badge/license-Apache%202.0-blue.svg)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.1.0-green.svg)](https://github.com/MeatyAri/slideflare/releases)
[![Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![Svelte](https://img.shields.io/badge/frontend-Svelte-red.svg)](https://svelte.dev/)

---

## 🤖 Generate Entire Slide Decks with AI

Stop writing slides. Just **describe them**.

Use the **[slideflare-slides](https://github.com/MeatyAri/slideflare-slides)** skill — a lightweight AI agent that takes plain-language prompts and outputs complete, production-ready slide decks in Markdown:

> `"Create a 12-slide deck on Rust async runtime internals. Cover tokio's executor loop, scheduler design, and include benchmarks comparing blocking vs non-blocking I/O."`

That's it. You get:

- ✅ **Multi-slide decks** — coherent narrative flow, not just bullet points
- ✅ **LaTeX math** — `$E = mc^2$` rendered as MathML, no config needed
- ✅ **Tailwind styling** — gradients, color palettes, responsive layouts — all via utility classes
- ✅ **Images & media** — embedded images, videos with controls
- ✅ **Code blocks** — syntax-highlighted source snippets

Perfect for lightning-fast talks, internal docs, teaching materials, and conference submissions.

![Slideflare Demo](./docs/images/github-banner.webp)

```
Describe your deck → slideflare-slides generates the Markdown → open in SlideFlare → present
```

---

## ✨ Features

- **Markdown-native** — Write slides with YAML frontmatter. GitHub Flavored Markdown + syntax highlighting.
- **LaTeX math** — Inline and display math rendered to MathML via [pulldown-latex](https://github.com/raphlinus/pulldown-latex).
- **Rich media** — Images (PNG, JPG, GIF, SVG, WebP), videos (MP4, WebM, AVI, MOV, OGV).
- **Tailwind CSS** — Full Tailwind utility class support for backgrounds, colors, and layouts.
- **Rust-powered** — Lightning-fast parsing, caching, and hot-reloading via Tauri 2.0.
- **Drag & drop** — Drop `.md` files onto the app to launch presentations instantly.
- **Command line** — Open a deck, or render one to PDF/HTML, straight from your shell.
- **Cross-platform** — Windows, macOS, Linux.

## 🚀 Quick Start

Write your slides in Markdown, separate with `---`:

```markdown
---
bg_color: bg-gradient-to-br from-blue-600 to-purple-700
text_color: text-white
title: Welcome!
---

# Hello World 🌍

Built with **Markdown**, styled with Tailwind, equations rendered as MathML.

---

## The Quadratic Formula

$$x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}$$

That's it.
```

Open SlideFlare and **drag and drop** your `.md` file — or double-click a slide file to launch it directly.

## ⌨️ Command line

```bash
slideflare deck.md                          # open a deck
slideflare export pdf  deck.md -o out.pdf   # render to PDF
slideflare export html deck.md -o out.html  # render to a single self-contained HTML file
slideflare export png  deck.md -o slides/   # one image per slide: slides/slide-01.png, ...
slideflare validate deck.md                 # check it parses (no window)
slideflare parse deck.md --json             # dump the parsed slides
slideflare skill install                    # install/update the skill for the agents picked last time
slideflare skill install -a claude-code     # ...or pick the agents to link it for
slideflare skill agents                     # list detected agents and how each gets the skill
slideflare skill status                     # is the installed skill the latest?
slideflare completions fish                 # shell completions (bash/zsh/fish/powershell/elvish)
```

`validate` and `parse` are headless — no window, no webview — so they are quick enough
for an editor's on-save hook or a pre-commit check.

Exports use a live webview offscreen. On Linux, the process still needs access to a
Wayland or X11 display. For an agent without display access, use
`xvfb-run -a slideflare export pdf deck.md -o out.pdf`. If the agent cannot create
the webview profile in its home directory, SlideFlare tries `XDG_RUNTIME_DIR` for
the export. You can also point `XDG_DATA_HOME` at a writable directory.

PNG export is the PDF export, rasterized in-process — no poppler or other tool to install,
same output on every platform. Images are 1280 px wide unless you pass `--width`, and the
image paths are printed one per line. Exporting into the same directory again replaces the
previous `slide-NN.png` files, so a deck that lost a slide never leaves a stale one behind.

Exit codes, for scripting: `0` success, `1` failure, `2` bad arguments, `3` the deck did
not parse, `4` the export timed out.

## 🎯 Examples

A full 15-slide walkthrough covering every feature: [intro-to-slideflare.md](examples/intro-to-slideflare.md)

## 📥 Installation

Download from [GitHub Releases](https://github.com/MeatyAri/slideflare/releases):

| Platform | File                             |
| -------- | -------------------------------- |
| Linux    | `slideflare-linux-x64`           |
| macOS    | `slideflare-macos-universal.dmg` |
| Windows  | `slideflare-windows-x64.exe`     |

### Arch Linux (AUR)

Install the stable release or latest git version with [paru](https://github.com/Morganamilo/paru):

```bash
paru -S slideflare        # Stable release
paru -S slideflare-git    # Latest git HEAD
```

### Linux & macOS

On Hyprland, launch `slideflare` without WebKit overrides. With WebKitGTK 2.54 or
newer, SlideFlare ignores inherited `WEBKIT_DISABLE_COMPOSITING_MODE=1` and
`WEBKIT_DISABLE_DMABUF_RENDERER=1` for presentation windows on Hyprland.
Linux offscreen exports disable DMA-BUF automatically.

**Linux & macOS (binary):**

```bash
chmod +x slideflare && ./slideflare
```

**Windows:** Double-click the executable.

### Build from Source

Requires Rust (latest stable), Bun or Node.js 18+, and [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/MeatyAri/slideflare.git && cd slideflare
bun install
bun run tauri build
```

## 🛠️ Development

| Command               | Description                      |
| --------------------- | -------------------------------- |
| `bun run tauri dev`   | Start dev server with hot reload |
| `bun run check`       | TypeScript type checking         |
| `bun run lint`        | ESLint + Prettier                |
| `bun run tauri build` | Production binary                |

## 📝 Contributing

We welcome contributions! Here's how:

1. **🐛** Report bugs via [GitHub Issues](https://github.com/MeatyAri/slideflare/issues)
2. **💡** Suggest features and improvements
3. **📝** Improve documentation
4. **🔧** Submit pull requests

Please review our contributing guidelines and code of conduct before contributing.

## 🔮 Roadmap

### 0.2.0

- [x] AI-powered slide conversion (PowerPoint / PDF)
- [ ] Mermaid diagram support
- [ ] Shiki Magic Move for animated code transitions
- [ ] Custom themes via JSON config

### 0.3.0

- [ ] Multipart slides for complex layouts
- [ ] Parallel processing optimizations
- [x] PDF & HTML exports
- [ ] Online sharing with generated links

### Future

- [ ] Real-time collaborative editing
- [ ] Plugin system
- [ ] Mobile presentation controller
- [ ] Cloud synchronization

## 📜 License

This project is licensed under the **Apache 2.0 License**. See [LICENSE](LICENSE) for details.

---

**Made with ❤️ and ☕ by [Meatyari](https://github.com/MeatyAri)**

_Star ⭐ this repo if you find SlideFlare useful!_
