# bevel

A cross-platform (desktop + WASM) Rust GUI library for building apps that look and feel like
classic 2002-era Win32 applications, the kind built with:

- Borland C++ Builder 5
- Visual Studio 2002

**Early development:** there is no usable API yet. See [DESIGN.md](DESIGN.md) for the plan.

# Requirements

- Themes: The entire GUI should be customizable with some built in theme options (Classic, XP, Vista) and color schemes for each.
- Simple developer experience: We don't want a complicated library to work with. Strive to keep the API simple but powerful enough to build
  complex tools.
- Beyond simple components: One particular use case will require arbitrary rendering into a space inside of the GUI. I may not
  be explaining that clearly but in my head I see a "data studio" application that is rendering a 2d isometric map for a game. We
  will also need to draw simple images within components like button icons, list cells, etc.
- Performance: Apps built with the library should open fast and run smooth while consuming minimal system resources.

# License

MIT
