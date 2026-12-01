# Distribuição e assinatura dos instaladores

Os instaladores do **Ferro Studio** são gerados pelo workflow
[`.github/workflows/release.yml`](../.github/workflows/release.yml) com o
[`tauri-action`](https://github.com/tauri-apps/tauri-action):

| Plataforma | Arquivos |
|---|---|
| Windows (x86_64 e ARM64) | `.exe` (NSIS, instala para o usuário, sem pedir administrador; x64 e ARM64) e `.msi` (x64) |
| Linux (x86_64 e ARM64) | `.deb`, `.rpm`, `.AppImage` e `.pkg.tar.zst` (Arch Linux) |
| macOS (Apple Silicon ARM64 e Intel x86_64) | `.dmg` e `.app` |

Todos os instaladores também levam, em `executores/` nos recursos, o
`ferro-executor` dos seis sistemas (Windows, Linux e macOS, em x64 e ARM64).
O executor tem a VM e o Slint: um programa de console roda no terminal, um
jogo (`Graficos`, `Teclado`, `Mouse`, `Sons`) abre a janela gráfica e um
projeto Desktop com `.projeto` abre as telas. Um `.programa` empacota o
projeto de partida, suas fontes e os recursos alcançáveis na mesma raiz;
por exemplo, o jogo e suas bibliotecas do
[programa Arcade](adr/0025-programa-multi-projeto.md). No Linux, o executor depende só da libc e da
ALSA (`libasound.so.2`, do som); as bibliotecas gráficas só são carregadas ao
abrir uma janela. No Linux, ele é
compilado no Ubuntu 22.04 (glibc 2.35). Com eles a IDE gera executáveis e releases de
programas `.fer` para qualquer sistema, sem Rust instalado (Compilar ▾ →
Gerar executável / Lançar release). O job `executores` do workflow de release
compila os seis e os entrega aos jobs dos instaladores. Executáveis gerados
para macOS não são assinados: na primeira vez, o usuário abre com o botão
direito → Abrir.

A exportação Rust não é esse empacotamento: passar a pasta do programa à
CLI exporta um jogo nativo Macroquad, e passar o arquivo `.programa`
exporta o workspace Cargo completo sem o binário Macroquad integrado.
Compilar o código exportado exige a toolchain Rust/Cargo.

### Requisitos dos instaladores do Ferro Studio

Todo instalador confere os requisitos e instala as dependências que faltam:

- **Windows:** o NSIS e o MSI baixam e instalam o WebView2 quando ele não está
  no computador (padrão do Tauri); a IDE, a CLI `ferro` e os executores levam
  o runtime do C dentro (`staticVCRuntime` e `+crt-static`), sem precisar do
  Visual C++ Redistributable.
- **Linux:** os pacotes `.deb`, `.rpm` e Arch declaram o `webkit2gtk` e as
  demais bibliotecas, que o gerenciador de pacotes instala; o AppImage leva
  tudo dentro.
- **macOS:** o `Info.plist` pede o macOS 10.15 ou mais novo.

Os instaladores dos apps feitos no Ferro (Compilar ▾ → Criar instalador)
seguem a mesma regra; veja `docs/UX.md`.

O executável de terminal `ferro` é incluído nos instaladores: pacotes Linux
instalam `/usr/bin/ferro`; os instaladores Windows adicionam a pasta do CLI ao
`PATH` do usuário. No macOS, depois de copiar Ferro Studio para Aplicativos,
execute `install-ferro-cli.command` dentro dos recursos do app para instalar
`~/.local/bin/ferro` e registrar esse diretório no `~/.zprofile`. O AppImage é
portátil e não altera o `PATH`; extraia e instale o CLI com:

```bash
./Ferro-Studio.AppImage --appimage-extract
install -Dm755 squashfs-root/usr/bin/ferro "$HOME/.local/bin/ferro"
```

Se `~/.local/bin` ainda não estiver no `PATH`, adicione
`export PATH="$HOME/.local/bin:$PATH"` ao arquivo de inicialização do seu
shell e abra um novo terminal.

No **Arch Linux** (`x86_64` e `aarch64`), os pacotes `.pkg.tar.zst` são gerados automaticamente pelo grupo `linux_arch` em [`.github/workflows/release.yml`](../.github/workflows/release.yml) usando [`packaging/arch/PKGBUILD`](../packaging/arch/PKGBUILD) e [`packaging/arch/build-package.sh`](../packaging/arch/build-package.sh). Para instalar um pacote baixado: `sudo pacman -U ferro-studio-*.pkg.tar.zst`. Para gerar localmente: `bash packaging/arch/build-package.sh`.

## Como publicar uma versão

O número da versão e o histórico vêm dos commits, que seguem o padrão
[Conventional Commits](https://www.conventionalcommits.org/pt-br/) (`feat:`,
`fix:`, `docs:` etc.). Não é preciso editar versões à mão.

1. Garanta que a `main` está com o CI verde.
2. Em *Actions → Preparar release → Run workflow*, escolha a versão:
   - `automatica` (padrão): `feat` sobe o número do meio (0.1.0 → 0.2.0);
     só `fix` e outros tipos sobem o último (0.1.0 → 0.1.1); mudança
     incompatível (`feat!:` ou `BREAKING CHANGE`) sobe o primeiro a partir da
     1.0;
   - `patch`, `minor` ou `major` para forçar o tipo;
   - um número exato, como `1.0.0`.
3. O workflow atualiza `Cargo.toml`, `Cargo.lock`, `package.json`,
   `package-lock.json` e `tauri.conf.json`, acrescenta a versão ao
   [`CHANGELOG.md`](../CHANGELOG.md), faz o commit `chore(release): vX.Y.Z`
   na `main`, cria a tag e gera os instaladores.
4. Em *Releases* aparece um **rascunho** com as notas agrupadas
   (Novidades, Correções, Documentação, Manutenção) e os instaladores.
   Revise o texto, teste um instalador e clique em **Publish release**.

A IDE consulta o último release publicado para avisar sobre atualizações; o
rascunho não aparece para os usuários até ser publicado.

Para ver a versão e as notas sem alterar nada:

```bash
scripts/release.sh --dry-run
scripts/release.sh minor --dry-run
```

Se a geração dos instaladores falhar depois que a tag foi criada (por exemplo,
uma instabilidade no runner), abra a execução do *Preparar release* e use
**Re-run failed jobs**: ela reaproveita a mesma tag e o mesmo commit. Não rode
o *Preparar release* de novo, porque ele calcularia a versão seguinte.

### Outros caminhos

- Enviar uma tag manualmente (`git tag v0.2.0 && git push origin v0.2.0`)
  também gera os instaladores, mas não atualiza versões nem o changelog.
- *Actions → Release → Run workflow* sem tag gera um pré-lançamento de teste
  `v<número>-dev`.

Nenhum secret é obrigatório. Sem certificados, os instaladores são gerados e
publicados sem assinatura; configure os secrets abaixo para assinar.

## Assinatura no Windows

Sem assinatura, o Windows SmartScreen mostra "O Windows protegeu o seu
computador" ao abrir o instalador. O workflow assina o `.exe` e o `.msi`
automaticamente quando encontra **uma** das duas configurações abaixo nos
*secrets* do repositório (*Settings → Secrets and variables → Actions*). Depois
de gerar, ele confere com `Get-AuthenticodeSignature` e falha se a assinatura
não for válida.

Nenhum certificado pode ser criado pelo próprio projeto: ele precisa ser
emitido no nome de quem distribui o programa.

### Opção A — Azure Trusted Signing (recomendada)

Serviço da Microsoft de assinatura na nuvem; não há arquivo de certificado
para guardar e o custo é mensal e baixo. Exige validação de identidade da
organização ou pessoa.

1. No portal do Azure, crie uma conta **Trusted Signing**, um **perfil de
   certificado** (Public Trust) e conclua a validação de identidade.
2. Crie um *App registration* (service principal) e dê a ele o papel
   **Trusted Signing Certificate Profile Signer** na conta.
3. Cadastre os secrets:

| Secret | Valor |
|---|---|
| `AZURE_CLIENT_ID` | id do aplicativo (service principal) |
| `AZURE_CLIENT_SECRET` | segredo do aplicativo |
| `AZURE_TENANT_ID` | id do tenant |
| `AZURE_SIGNING_ENDPOINT` | ex.: `https://eus.codesigning.azure.net` |
| `AZURE_SIGNING_ACCOUNT` | nome da conta Trusted Signing |
| `AZURE_CERTIFICATE_PROFILE` | nome do perfil de certificado |

### Opção B — certificado de assinatura de código (.pfx)

Certificado OV ou EV comprado de uma autoridade (DigiCert, Sectigo, SSL.com
etc.). Desde 2023 as autoridades só entregam certificados novos em token de
hardware ou HSM na nuvem; se o seu fornecedor permitir exportar `.pfx`:

```bash
base64 -w0 certificado.pfx   # no Windows: certutil -encode certificado.pfx saida.txt
```

| Secret | Valor |
|---|---|
| `WINDOWS_CERTIFICATE` | conteúdo do `.pfx` em base64 |
| `WINDOWS_CERTIFICATE_PASSWORD` | senha do `.pfx` |

Se o certificado estiver só num HSM na nuvem do fornecedor, use o utilitário
dele no lugar do `trusted-signing-cli`, ajustando o `signCommand` no passo
"Assinatura Windows com Azure Trusted Signing" do workflow.

### Sobre o SmartScreen

A assinatura remove o aviso de "editor desconhecido" e garante que o arquivo
não foi alterado. O SmartScreen também considera a **reputação** do
certificado: nas primeiras semanas de um certificado novo ainda pode aparecer
o aviso para alguns usuários, até acumular downloads.

## Assinatura e notarização no macOS

Sem assinatura e notarização (o padrão, quando não há secrets), o macOS bloqueia
o app na primeira abertura: use o botão direito → **Abrir**. Para distribuir sem
esse aviso é preciso uma conta no Apple Developer Program.

1. Crie um certificado **Developer ID Application** e exporte como `.p12`.
2. Gere uma *app-specific password* em appleid.apple.com.
3. Cadastre os secrets:

| Secret | Valor |
|---|---|
| `APPLE_CERTIFICATE` | `.p12` em base64 |
| `APPLE_CERTIFICATE_PASSWORD` | senha do `.p12` |
| `APPLE_SIGNING_IDENTITY` | ex.: `Developer ID Application: Nome (TEAMID)` |
| `APPLE_ID` | e-mail da conta Apple |
| `APPLE_PASSWORD` | a app-specific password |
| `APPLE_TEAM_ID` | id do time |

O `tauri-action` assina e envia para notarização automaticamente quando esses
secrets existem.

## Linux

Pacotes `.deb`/`.rpm`/`.AppImage` não exigem assinatura para instalar. O
checksum de cada arquivo aparece na página do release.

## Toolchain Rust e arquivos suportados

Programas **Ferro (`.fer`)** e exercícios **`.licao`** executam e
depuram diretamente na máquina virtual embutida na IDE, sem precisar instalar
nada além do instalador.

O CLI instalado executa programas `.fer` com `ferro programa.fer`; a validação
usa `ferro valida [arquivo-ou-pasta]`. Ele não precisa da toolchain Rust para
executar Ferro. Para desenvolver no repositório, `cargo run -p ferro-cli --`
continua sendo uma forma de iniciar o mesmo binário.

Os instaladores não incluem nem instalam `rustc`. A toolchain Rust
([rustup.rs](https://rustup.rs)) só é necessária para executar arquivos `.rs`,
projetos Cargo, a verificação real com `rustc` no Laboratório de Ownership e a
opção **Executar como Rust**.

Arquivos legados `.por` e `.pex` não são suportados nesta versão (ADR 0016).
