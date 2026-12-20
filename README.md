# SeedAtlas

Advanced Minecraft world-discovery workspace.

## Current milestone
This milestone provides a mobile-first query designer, biome and structure rules, seed range and worker controls, reproducible JSON export, and GitHub Pages deployment. It does **not** claim to calculate authentic terrain or return verified matching seeds yet.

## Deployment
In repository Settings → Pages, choose **GitHub Actions** as the source. Pushes to main build and deploy the Vite application.

## Engine integrity roadmap
- Java: integrate a version-pinned world-generation engine and validate against known seeds.
- Rust Edition: integrate its actual generator independently; do not assume Java parity.
- Worker: chunked, resumable GitHub Actions jobs and downloadable result artifacts.
- Validation: re-check every candidate before marking it verified.

GitHub Pages is static hosting and cannot safely contain a private GitHub token. The current app exports a query specification; authenticated workflow dispatch requires a deliberate auth design. Never embed a PAT in frontend code.