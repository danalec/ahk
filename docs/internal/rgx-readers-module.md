# Proposta futura: recursos de leitura do `rgx` no `ahk` via módulo embutido (`#Import Rgx`)

> **Status**: rascunho de arquitetura para implementação futura (não implementado).  
> **Local**: guardado em `/docs/designs/` (ignorado pelo Git em `.gitignore`).

---

## 1. Objetivo e restrições do projeto

Expor recursos de leitura, extração, busca e inspeção do ecossistema `rgx` (`rgx-core` e `rgx-adapters-*`) para scripts AHK mantendo intactos os contratos atuais do workspace:

1. **Pureza dos dialetos oficiais (`v1` / `v2`)**: nenhum novo nome global pode vazar para scripts `v1` ou `v2` puros (mesmo princípio de `crates/ahk/src/extensions.rs`).
2. **Núcleo `crates/ahk` em `no_std + alloc` sem I/O**: toda leitura de disco/SO continua encapsulada atrás do trait `Desktop` (`crates/ahk/src/desktop/mod.rs`) e implementada em `crates/ahk-box`.
3. **Tamanho de binário e compilação modular**: adaptadores opcionais (`pdf`, `office`, `archive`, `tabular`, `media`, `mail`, `inspect`, `search`) ficam atrás de Cargo *features* opcionais em `crates/ahk-box` (e desligados em `ahk-dll --features mini`).

---

## 2. Importação via módulo built-in (`#Import Rgx`)

Sim — o projeto já possui suporte a módulos built-in virtuais na camada v2.1:

- Em `crates/ahk-cli/src/modules.rs` (função `builtin_ahk_and_main_modules_resolve_without_disk_lookup`, linhas ~207–208), os nomes `AHK` e `__Main` já são resolvidos diretamente sem buscar arquivos em disco.
- Em `crates/ahk/src/modules.rs` e `crates/ahk/src/runtime.rs`, os prefixos de módulos são registrados antes do parse (`Mod.Func` é interpretado como exportação do módulo em vez de chamada de método comum).

Seguindo o mesmo caminho, `#Import Rgx` (virtual/embutido) permitiria importar sob demanda sem poluir o escopo global:

```ahk
; Importa o namespace completo
#Import Rgx
texto := Rgx.ReadText("contrato.pdf")
dados := Rgx.JsonParse(FileRead("config.json"))
info  := Rgx.Inspect("imagem.jpg")

; Importação seletiva com alias
#Import {ReadText, Search, JsonParse as ParseJson} from Rgx

; Alias do módulo inteiro
#Import Rgx as Doc
```

### Alternativa futura para `v1` (onde `#Import` não existe)

Caso no futuro seja necessário expor parte dessas funções em scripts `v1`, o acesso deve permanecer opt-in atrás de flag/dialeto dedicado (ex.: `--dialect=h1` ou `--dialect=ks`), evitando quebrar testes da tabela pura de `v1`.

---

## 3. Divisão de responsabilidades por crate

### 3.1 `crates/ahk` (`no_std + alloc`, puro em memória)

- **Registro do módulo virtual `Rgx`**:
  - Expor a interface do módulo `Rgx` (ou submódulos) no runtime quando `#Import Rgx` for resolvido.
- **Operações puras em memória via `rgx-core` (`default-features = false`)**:
  - `JsonParse(text)` / `JsonGet(text, path)` usando `rgx_core::djson::ondemand` convertendo para `Map` / `Array` nativos do AHK (ou extração direta sem alocar árvore completa).
  - `DetectType(bytes_or_buf)` usando `rgx_core::filetype` sobre `Buffer` / bytes (identificação por magic bytes).
  - `FuzzyMatch` / `Sha256` / `Base64` / decodificação de charset em memória (`rgx_core::{fuzzy, sha256, base64, charset, encoding}`).
- **Contrato no `Desktop` (`crates/ahk/src/desktop/mod.rs`)**:
  - Adicionar um sub-trait `pub trait Documents` (ou métodos com implementação default em `Files` retornando `Err("this desktop cannot ...")`) para operações que acessam caminhos em disco:
    - `read_document_text(&mut self, path: &str, opts: &DocumentReadOptions) -> Result<DocumentText, String>`
    - `inspect_file(&mut self, path: &str) -> Result<FileMeta, String>`
    - `archive_list(&mut self, path: &str, opts: &ArchiveOptions) -> Result<Vec<ArchiveEntry>, String>`
    - `archive_read(&mut self, archive_path: &str, member: &str, max_bytes: usize) -> Result<Vec<u8>, String>`
    - `search_files(&mut self, root: &str, pattern: &str, opts: &SearchOptions) -> Result<Vec<SearchHit>, String>`
  - Os testes unitários/integração de `crates/ahk` continuam sem I/O real usando implementações `Fake`.

### 3.2 `crates/ahk-box` (`std`, disco e adaptadores)

- **Implementação concreta do sub-trait `Documents` / `Files`**:
  - Leitura eficiente de arquivos grandes com `rgx_core::memmap2`.
  - Pipeline uniforme para `rgx_core::Outcome::Members` (arquivos compactados e anexos com limites de profundidade e tamanho).
  - Cargo *features* opcionais granulares e um pacote agregado:
    - `rgx-pdf` (`rgx-adapters-pdf`: texto de PDFs in-process, xref + streams + ObjStm + CID fonts)
    - `rgx-office` (`rgx-adapters-office`: `.docx`, `.xlsx`, `.pptx`, ODF, e-books)
    - `rgx-archive` (`rgx-adapters-archive`: `.zip`, `.tar`, `.cpio`, `.7z`, descompressores)
    - `rgx-tabular` (`rgx-adapters-tabular`: leitura read-only de SQLite, DBF, Shapefile)
    - `rgx-media` (`rgx-adapters-media`: EXIF/TIFF, tags de áudio, FITS, DICOM)
    - `rgx-mail` (`rgx-adapters-mail`: `.mbox`, `.eml` com recursão MIME)
    - `rgx-inspect` (`rgx-adapters-inspect`: magic identification e estruturas embutidas)
    - `rgx-search` (`rgx-search` / `rgx_core::searcher`)
    - Feature agregadora `rgx-readers` (habilitada por padrão apenas no CLI completo ou sob demanda; desabilitada em `ahk-dll --features mini`).

### 3.3 `crates/ahk-cli` (`std`, runner / includes / MCP / servidor)

- **Resolução de `#Import Rgx` sem I/O** em `crates/ahk-cli/src/modules.rs` (mesmo ponto em que `AHK` e `__Main` são tratados).
- **Detecção automática de encoding em scripts/#Include** em `crates/ahk-cli/src/includes.rs` usando `rgx_core::charset` / `encoding`.
- **Opcional MCP / CLI**: expor ferramentas de busca rápida em repositórios/corpus AHK via `rgx-core::searcher` no servidor MCP (`crates/ahk-cli/src/mcp.rs`).

---

## 4. Melhorias transparentes (ganhos sem nova sintaxe)

Mesmo antes (ou além) do módulo `#Import Rgx`, partes leves e `no_std` de `rgx-core` podem acelerar e fortalecer recursos já existentes:

1. **Scanning literal em `crates/ahk`**: usar `rgx_core::memchr` / `literal` / `prefilter` para acelerar `InStr`, `StrReplace` e pesquisas em textos/buffers longos.
2. **Charset/Encoding em `ahk-box` e `ahk-cli`**: usar `rgx_core::charset` e `encoding` na leitura de scripts legados, `FileRead`, `IniRead` e buffers de texto com codepages variadas.
3. **Leitura de arquivos grandes em `ahk-box`**: usar `rgx_core::memmap2` quando seguro e compatível com as flags de compartilhamento de arquivo.

---

## 5. Segurança, limites e checklist de implementação futura

- **Proteção contra arquivos malformados / zip bombs**: definir tetos explícitos por padrão (`max_depth`, `max_bytes`, `max_members`), propagando erros claros de runtime em vez de alocar sem limite.
- **Compatibilidade `no_std`**: manter `--no-default-features --target x86_64-unknown-none` compilando em `crates/ahk` (usando apenas módulos `no_std` do `rgx-core`).
- **Build reduzido (`ahk-dll --features mini`)**: garantir que nenhuma dependência de adaptadores pesados entre no perfil `mini`.
- **Validação cruzada**: adicionar testes com `Fake` desktop em `crates/ahk`, testes de integração de módulos em `crates/ahk-cli`, e testes reais de leitura em `crates/ahk-box` (Linux + Windows).
