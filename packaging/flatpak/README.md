# Empaquetado Flatpak (Linux)

El manifiesto `com.migue.opendialogue.yml` compila `libass`, `libplacebo`, `mpv` (`libmpv`) y `rod-app` dentro del runtime `org.freedesktop.Platform//24.08`.

Como `flatpak-builder` compila sin red, primero hay que generar `cargo-sources.json` a partir de `Cargo.lock` (el workflow de release en GitHub Actions lo hace automáticamente):

```bash
python3 flatpak-cargo-generator.py Cargo.lock -o packaging/flatpak/cargo-sources.json
flatpak-builder --force-clean --repo=repo build-dir packaging/flatpak/com.migue.opendialogue.yml
flatpak build-bundle repo OpenDialogue-2.0.0-linux-x86_64.flatpak com.migue.opendialogue
```
