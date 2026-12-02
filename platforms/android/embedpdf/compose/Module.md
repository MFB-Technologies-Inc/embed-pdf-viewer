# Module embedpdf-compose

Jetpack Compose views over the models in `embedpdf-models`, drawn with Material 3. `PdfReader` is
the whole reader in one composable: pages, search, thumbnails, panels, tools and history. The
smaller pieces it's built from, such as `StageReader`, `SearchBar` and `ThumbnailStrip`, are
public too, so you can lay out your own screen.
