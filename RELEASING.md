# Release do Sentinel

1. Suba a versão em `Cargo.toml` e `widget/Cargo.toml` (as duas iguais) e leve à `main` por PR.
2. Crie e empurre a tag `vX.Y.Z` na `main`. `dev/check-version.sh` recusa uma tag diferente da
   versão dos manifestos.
3. O `release.yml` constrói, testa em contêineres limpos e publica a release com o tarball e o
   `SHA256SUMS`.

## Depois da release

- [ ] **A aparência do widget mudou nesta release?** (ícone, cores, layout, textos do widget)
  Regenere a captura do site e os cartões de compartilhamento, a partir do pacote publicado:
  `cd site && npm run capture -- vX.Y.Z`. Confira as imagens e abra um PR com elas
  ([site/README.md](site/README.md)).
