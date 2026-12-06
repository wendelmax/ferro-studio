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

A exportação Web de jogos (`ferro exportar-web` ou pela IDE) gera um pacote estático em `dist/` com `ferro_wasm.wasm` e `game-runner.js`, também sem exigir Rust/Cargo instalados.

Já a exportação Rust é um fluxo separado: passar a pasta do programa à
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
publicados sem assinatura, exatamente como antes; configure os secrets abaixo
para assinar.

## Como a assinatura liga e desliga

Cada job de instaladores calcula uma variável a partir dos secrets
(`ASSINAR_WINDOWS` e `ASSINAR_MACOS` no
[`release.yml`](../.github/workflows/release.yml)). Ela fica vazia quando os
secrets obrigatórios não existem e, nesse caso:

- nenhum passo de assinatura roda;
- nenhuma variável `APPLE_*`, `AZURE_*` ou `signCommand` chega ao Tauri;
- a etapa de verificação também é pulada.

Basta cadastrar os secrets para que o próximo release saia assinado; para
desligar, apague-os. Os secrets ficam em *Settings → Secrets and variables →
Actions → New repository secret* (ou `gh secret set NOME` no terminal, que lê
o valor da entrada padrão). Secrets de repositório não chegam a execuções
disparadas por forks.

| Plataforma | Liga quando existem | Verificação no workflow |
|---|---|---|
| Windows | `WINDOWS_CERTIFICATE`, **ou** os seis `AZURE_*` | `Get-AuthenticodeSignature` em cada `.exe`/`.msi`: falha se não for `Valid` ou não tiver carimbo de tempo |
| macOS | `APPLE_CERTIFICATE` e `APPLE_CERTIFICATE_PASSWORD` | `codesign --verify --deep --strict` no `.app`; com notarização, também `xcrun stapler validate` e `spctl --assess` |

## Assinatura no Windows

Sem assinatura, o Windows SmartScreen mostra "O Windows protegeu o seu
computador" ao abrir o instalador. O workflow assina o `.exe` e o `.msi`
automaticamente quando encontra **uma** das duas configurações abaixo. Se as
duas existirem, vale o certificado `.pfx`.

Nenhum certificado pode ser criado pelo próprio projeto: ele precisa ser
emitido no nome de quem distribui o programa.

### Opção A — Azure Trusted Signing (recomendada)

Serviço da Microsoft de assinatura na nuvem (no portal aparece hoje como
**Artifact Signing**); não há arquivo de certificado para guardar e o custo é
mensal e baixo. Exige validação de identidade da organização ou pessoa.

1. No portal do Azure, crie uma conta **Trusted Signing**, conclua a
   **validação de identidade** e crie um **perfil de certificado** do tipo
   *Public Trust*. Anote a região da conta: ela define o endpoint (ex.:
   `https://eus.codesigning.azure.net` no East US,
   `https://wus2.codesigning.azure.net` no West US 2).
2. Em *Microsoft Entra ID → App registrations*, crie um aplicativo, gere um
   *client secret* e dê ao aplicativo o papel **Trusted Signing Certificate
   Profile Signer** na conta (em *Access control (IAM)*).
3. Cadastre os seis secrets (todos são necessários; com algum faltando a
   assinatura fica desligada e o passo "Conferir configuração de assinatura"
   avisa quais faltam):

| Secret | Valor |
|---|---|
| `AZURE_CLIENT_ID` | *Application (client) ID* do aplicativo |
| `AZURE_CLIENT_SECRET` | valor do *client secret* |
| `AZURE_TENANT_ID` | *Directory (tenant) ID* |
| `AZURE_SIGNING_ENDPOINT` | endpoint da região, ex.: `https://eus.codesigning.azure.net` |
| `AZURE_SIGNING_ACCOUNT` | nome da conta Trusted Signing |
| `AZURE_CERTIFICATE_PROFILE` | nome do perfil de certificado |

O workflow instala o
[`artifact-signing-cli`](https://github.com/Levminer/artifact-signing-cli)
(o mesmo indicado no guia de assinatura do Tauri v2) e o passa ao Tauri como
`bundle.windows.signCommand`, num arquivo de configuração extra gerado na hora.
O Tauri chama o comando para o executável do app e para cada instalador.
O `artifact-signing-cli` usa o `signtool` do Windows SDK e o Azure CLI; o
workflow localiza o `signtool` x64 mais novo e o `az.cmd` do runner e os passa
em `SIGNTOOL_PATH` e `AZURE_CLI_PATH`, em vez de depender dos caminhos fixos
da ferramenta.

### Opção B — certificado de assinatura de código (.pfx)

Certificado OV ou EV comprado de uma autoridade (DigiCert, Sectigo, SSL.com
etc.). Desde 2023 as autoridades só entregam certificados novos em token de
hardware ou HSM na nuvem; se o seu fornecedor permitir exportar `.pfx`:

```bash
base64 -w0 certificado.pfx | gh secret set WINDOWS_CERTIFICATE
gh secret set WINDOWS_CERTIFICATE_PASSWORD   # digita a senha
```

No Windows, `certutil -encode certificado.pfx saida.txt` gera o base64 (tire
as linhas `BEGIN`/`END`).

| Secret | Valor |
|---|---|
| `WINDOWS_CERTIFICATE` | conteúdo do `.pfx` em base64 |
| `WINDOWS_CERTIFICATE_PASSWORD` | senha do `.pfx` |

O workflow importa o `.pfx` no repositório de certificados do runner e passa a
impressão digital ao Tauri (`certificateThumbprint`); o `digestAlgorithm`
(`sha256`) e o `timestampUrl` já estão no
[`tauri.conf.json`](../apps/desktop/src-tauri/tauri.conf.json).

Se o certificado estiver só num HSM na nuvem do fornecedor, use o utilitário
dele no lugar do `artifact-signing-cli`, ajustando o `signCommand` no passo
"Assinatura Windows com Azure Trusted Signing" do workflow.

### Sobre o SmartScreen

A assinatura remove o aviso de "editor desconhecido" e garante que o arquivo
não foi alterado. O SmartScreen também considera a **reputação** do
certificado: nas primeiras semanas de um certificado novo ainda pode aparecer
o aviso para alguns usuários, até acumular downloads.

O instalador ARM64 é gerado no runner `windows-11-arm`. Se a ferramenta de
assinatura da opção A não funcionar nele, o job ARM64 falha no passo de
assinatura ou de verificação e o x64 segue normalmente; nesse caso, abra uma
issue com o log.

## Assinatura e notarização no macOS

Sem assinatura e notarização (o padrão, quando não há secrets), o macOS bloqueia
o app na primeira abertura: use o botão direito → **Abrir**. Para distribuir sem
esse aviso é preciso uma conta no Apple Developer Program (anual).

1. Em [developer.apple.com](https://developer.apple.com/account/resources/certificates/list),
   crie um certificado **Developer ID Application** (é o tipo para distribuir
   fora da App Store; *Apple Development* não serve). Instale-o no Acesso às
   Chaves de um Mac e exporte certificado + chave privada como `.p12`, com
   senha.
2. Escolha **uma** forma de notarização:
   - **chave de API do App Store Connect** (recomendada, não depende de uma
     pessoa): em *Users and Access → Integrations → App Store Connect API*,
     crie uma chave com papel *Developer* e baixe o `AuthKey_XXXX.p8` (só pode
     ser baixado uma vez);
   - **Apple ID**: gere uma *app-specific password* em
     [account.apple.com](https://account.apple.com).
3. Cadastre os secrets:

```bash
base64 -i certificado.p12 | gh secret set APPLE_CERTIFICATE
gh secret set APPLE_CERTIFICATE_PASSWORD
gh secret set APPLE_API_PRIVATE_KEY < AuthKey_XXXX.p8
```

| Secret | Obrigatório | Valor |
|---|---|---|
| `APPLE_CERTIFICATE` | sim | `.p12` em base64 |
| `APPLE_CERTIFICATE_PASSWORD` | sim | senha do `.p12` |
| `APPLE_SIGNING_IDENTITY` | não | ex.: `Developer ID Application: Nome (TEAMID)`; se faltar, o workflow usa a primeira identidade *Developer ID Application* do `.p12` |
| `APPLE_API_ISSUER` | notarização por chave de API | *Issuer ID* da página de chaves |
| `APPLE_API_KEY` | notarização por chave de API | *Key ID* (o `XXXX` do arquivo) |
| `APPLE_API_PRIVATE_KEY` | notarização por chave de API | conteúdo do `AuthKey_XXXX.p8` |
| `APPLE_ID` | notarização por Apple ID | e-mail da conta Apple |
| `APPLE_PASSWORD` | notarização por Apple ID | a app-specific password |
| `APPLE_TEAM_ID` | notarização por Apple ID | id do time (10 caracteres) |

Com os secrets, o passo "Assinatura macOS" importa o `.p12` num keychain
temporário do runner, assina com runtime endurecido a CLI `ferro` e os
executores macOS que vão como recurso dentro do `.app` (a notarização recusa
binários sem assinatura) e exporta para o Tauri `APPLE_SIGNING_IDENTITY` e as
credenciais de notarização (`APPLE_API_*` ou `APPLE_ID`/`APPLE_PASSWORD`/
`APPLE_TEAM_ID`). O Tauri assina o `.app`, envia para notarização, grampeia o
ticket e gera o `.dmg`. Só com o certificado e sem credenciais de notarização,
o app sai assinado mas não notarizado (o workflow avisa) e o Gatekeeper ainda
mostra o alerta. No fim do job, sempre, mesmo com falha, o passo "Limpar
keychain de assinatura" apaga o keychain temporário e a chave `.p8`.

## Renovação e expiração

Assinaturas feitas com **carimbo de tempo** continuam válidas depois que o
certificado expira: só os releases novos precisam do certificado renovado.

| Item | Validade | O que fazer |
|---|---|---|
| Azure Trusted Signing | o serviço renova os certificados sozinho (vida curta, de dias) | manter a assinatura do Azure ativa e a validação de identidade em dia |
| `AZURE_CLIENT_SECRET` | escolhida ao criar (máx. 24 meses) | criar um novo *client secret* antes do vencimento e atualizar o secret |
| Certificado `.pfx` OV/EV | 1 ano (máximo atual das autoridades) | renovar com a autoridade e atualizar `WINDOWS_CERTIFICATE` e a senha |
| Developer ID Application | 5 anos | criar outro, exportar o `.p12` e atualizar `APPLE_CERTIFICATE`, a senha e, se usado, `APPLE_SIGNING_IDENTITY` |
| Apple Developer Program | 1 ano | manter a assinatura paga; vencida, a notarização falha |
| Chave de API / app-specific password | não expiram; revogáveis | se revogar, gerar outra e atualizar o secret |

Anote os vencimentos num lembrete do projeto. Quando um certificado vence ou é
revogado, o passo de assinatura ou de verificação falha no release seguinte,
em vez de publicar instaladores sem assinatura.

## Como verificar a assinatura localmente

**Windows** (PowerShell):

```powershell
Get-AuthenticodeSignature .\Ferro.Studio_X.Y.Z_x64-setup.exe | Format-List
# ou, com o Windows SDK:
signtool verify /pa /v .\Ferro.Studio_X.Y.Z_x64_pt-BR.msi
```

O status deve ser `Valid` e o editor deve ser o nome do titular do
certificado. Em *Propriedades → Assinaturas Digitais* aparece o mesmo.

**macOS**:

```bash
hdiutil attach Ferro.Studio_X.Y.Z_aarch64.dmg
codesign --verify --deep --strict --verbose=2 "/Volumes/Ferro Studio/Ferro Studio.app"
spctl --assess --type execute --verbose=4 "/Volumes/Ferro Studio/Ferro Studio.app"
xcrun stapler validate "/Volumes/Ferro Studio/Ferro Studio.app"
```

O `spctl` deve responder `accepted` com `source=Notarized Developer ID`.

## Linux

Pacotes `.deb`/`.rpm`/`.AppImage` não exigem assinatura para instalar. O
checksum de cada arquivo aparece na página do release.

## Toolchain Rust e arquivos suportados

Programas **Ferro (`.fer`)** e exercícios **`.licao`** executam e
depuram diretamente na máquina virtual embutida na IDE, sem precisar instalar
nada além do instalador.

O CLI instalado executa programas `.fer` com `ferro programa.fer`, valida
arquivos ou pastas com `ferro valida [arquivo-ou-pasta]` e testa exercícios com
`ferro testar <arquivo.licao>`. Ele não precisa da toolchain Rust para
executar Ferro. Para desenvolver no repositório, `cargo run -p ferro-cli --`
continua sendo uma forma de iniciar o mesmo binário.

Os instaladores não incluem nem instalam `rustc`. A toolchain Rust
([rustup.rs](https://rustup.rs)) só é necessária para compilar projetos Cargo
exportados ou executar workspaces Cargo na IDE.

Arquivos legados `.por` e `.pex` não são suportados nesta versão (ADR 0016).
