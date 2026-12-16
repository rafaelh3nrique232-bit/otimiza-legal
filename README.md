# Otimiza Legal

Otimizador leve para jogar no Windows. Quando um jogo abre, o app aplica otimizações
**reversíveis**. Durante a partida, o **vigia** monitora o PC e corrige ou avisa. Quando
o jogo fecha, **tudo volta exatamente como estava**.

Feito em **Rust + Tauri 2**, com interface em HTML/CSS/JS puro. Código aberto (MIT), custo zero.

> **Versão 0.3.** O núcleo tem 39 testes automáticos e o app completo rodou em modo
> simulação, com medição de FPS de teste. O build para Windows acontece no GitHub Actions
> (veja abaixo). Teste numa máquina sua, com um ponto de restauração criado.

## Novo na v0.3: modo Turbo, FPS medido e relatórios

**A pergunta certa é "funcionou no meu PC?"**: a v0.3 mede isso. O app passa a medir o FPS
real de cada partida com o **PresentMon**, da Intel (código aberto, licença MIT), que lê os
quadros pelo rastreamento de eventos do Windows, de fora do jogo, sem injetar nada. O
instalador já traz o PresentMon.

- **Painel:** FPS ao vivo, 1% low, travadas e se o gargalo é a placa de vídeo ou o processador.
- **Medir sem otimizar (referência):** grava uma partida sem mudar nada no PC, para servir de base.
- **Aba Relatórios:** lista todas as partidas, com gráfico de FPS e CPU ao longo do tempo,
  e **compara** uma partida de referência com uma otimizada. O resultado diz, honestamente,
  se ajudou, se piorou ou se a diferença está dentro da variação normal (±3%).
- **Log em texto** (`otimiza-legal.log`) com tudo o que o app fez, e partidas em CSV
  (abrem no Excel). Há botões para "Ver log", "Abrir pasta de logs" e "Copiar relatório".

Para medir FPS, o app precisa estar aberto **como administrador** (exigência do Windows para o
rastreamento de eventos).

**Perfil Turbo** (o mais agressivo). Tudo do Competitivo, mais:

| Otimização | O que faz | Admin |
|---|---|---|
| Plano Desempenho Máximo | Cria um plano "Desempenho Máximo" só para a partida (processador sem economia nem núcleos estacionados) e apaga depois. Se o Windows bloquear, usa o Alto desempenho | não |
| Serviços em segundo plano | Pausa SysMain, DiagTrack, BITS e MapsBroker durante a partida | sim |
| Congelar apps escolhidos | Congela por completo os apps da lista "Congelar durante o jogo" (começa vazia) e descongela depois | não |
| Jogos em janela | Liga a otimização do Windows 11 para jogos DX10/11 em janela ou sem borda | não |
| Transparência | Desliga os efeitos de transparência durante a partida | não |

**Ficou de fora, de propósito:** ajustes que circulam como "tweaks de FPS" mas só valem
depois de reiniciar o PC (MMCSS, NetworkThrottlingIndex, resolução global do timer). Esses
não dá para ligar e desligar por partida, e a diferença medida costuma ser nula. Também
continuam de fora overclock, desligar o antivírus e mexer em jogos com anti-cheat.

## Novo na v0.2: pasta do jogo e texturas atrasadas

A aba **Pasta do jogo** analisa o que costuma causar texturas atrasadas e diz o que fazer:

| Verificação | O que olha |
|---|---|
| Disco do jogo | SSD ou HD (HD é a causa número 1 de texturas atrasadas) |
| Espaço livre | Menos de 15% livre deixa streaming e cache mais lentos |
| Memória de vídeo | Placa e VRAM (4 GB ou menos: texturas no Médio) |
| Memória RAM | Menos de 16 GB = mais leitura de disco durante o jogo |
| Anti-cheat | Easy Anti-Cheat, BattlEye, Vanguard, Ricochet, ACE, FACEIT… |
| Motor do jogo | Unreal, Unity ou Source 2 |
| Cache de shaders | Tamanho dos caches DirectX, NVIDIA, AMD e Intel |
| Pré-cache da Steam | Se a Steam baixou shaders prontos para o jogo |
| Agendamento de GPU | Se o HAGS está ligado (só informa e explica como testar) |

**Ajuste de streaming de texturas (jogos Unreal sem anti-cheat):** define
`r.Streaming.PoolSize` (sugestão: metade da VRAM, editável) e
`r.Streaming.LimitPoolSizeToVRAM=1` no `Engine.ini` **do usuário**. O conteúdo original
fica guardado em `ajustes_jogos.json` e o botão **Desfazer** devolve o arquivo exatamente
como era. Esse ajuste é permanente: não é desfeito ao sair do modo jogo.

**O que o app não faz, de propósito:** mexer em arquivos dentro da pasta de instalação,
mexer em qualquer arquivo de jogos com anti-cheat (risco de banimento) e adicionar
exclusões no antivírus (é o que vírus fazem, e o app passaria a ser marcado).

**Também novo:**
- Otimização **Indexação do Windows**: pausa o Windows Search durante a partida para ele
  não disputar o disco com o jogo. Precisa de administrador.
- Regra do vigia **Disco disputado**: se outro programa usa muito o disco por vários
  segundos, baixa a prioridade dele. Se for o antivírus, só avisa.
- O app **aprende o caminho do jogo** na primeira vez que ele abre. Também dá para escolher
  o `.exe` na mão.

## Otimizações do Windows

| Otimização | O que muda | Precisa de admin |
|---|---|---|
| Plano de energia | Alto desempenho durante o jogo | não |
| Prioridade do jogo | Prioridade Alta via opção nativa do Windows (IFEO), sem abrir o processo do jogo | sim |
| Apps em segundo plano | Baixa a prioridade dos apps da sua lista (não fecha nada) | não |
| Windows Update e entrega | Pausa `wuauserv`, `UsoSvc` e `DoSvc` | sim |
| Indexação do Windows | Pausa o Windows Search (`WSearch`) | sim |
| Memória em espera | Esvazia uma vez, só se a RAM livre estiver abaixo do limite | sim |
| Notificações | Silencia os toasts do Windows | não |
| GPU dedicada | Marca o jogo para a placa de alto desempenho (notebooks) | não |
| Modo de Jogo e gravação *(avançado)* | Liga o Modo de Jogo, desliga a gravação do Game Bar | não |
| Rede — Nagle *(avançado)* | `TcpAckFrequency` e `TCPNoDelay` nas placas ativas | sim |

**Perfis prontos:** Leve, Equilibrado (padrão), Competitivo e Notebook. Mexeu em qualquer
item, vira **Personalizado**. Cada jogo pode ter um perfil próprio.

**Vigia** (a cada 2 s, só com o modo jogo ligado). Cada regra tem três modos: *Corrigir*,
*Só avisar* ou *Desligado*. Os limites são editáveis.
- App pesando em segundo plano → baixa a prioridade dele
- RAM quase cheia → esvazia a memória em espera e mostra quem ocupa mais
- Disco disputado por outro programa → baixa a prioridade dele (se for o antivírus, só avisa)
- Plano de energia trocado por outro programa → reaplica
- Notebook na bateria → avisa
- Superaquecimento → avisa (quando o Windows expõe os sensores)

**Para ficar tranquilo:** você vê a prévia do que vai mudar (valor atual → novo) e tem um
botão "Desligar tudo". Há um histórico de cada partida, as listas de apps e de protegidos
são editáveis e as configurações ficam num arquivo de texto (`config.toml`).

## Regras de segurança (valem para todo código novo)

- **Nunca** ler ou escrever na memória do jogo. **Nunca** injetar DLL, overlay ou hook. **Sem driver de kernel.**
- Processos de anti-cheat (Vanguard, Easy Anti-Cheat, BattlEye, FACEIT…), antivírus e do
  Windows ficam **sempre protegidos**, mesmo que alguém os coloque numa lista.
- Se o Windows negar acesso, o app aceita e segue em frente. Ele não tenta contornar.
- Toda mudança vai para o **diário** (`diario.json`) **antes** de seguir. Se o PC desligar
  no meio do jogo, o app desfaz tudo na próxima vez que abrir.
- Sem compactador (UPX), sem ofuscação e sem baixar código em tempo de execução.
- As chamadas ao Windows são declaradas à mão em `sistema/windows.rs`, poucas e fáceis de auditar.

## Como gerar o instalador (grátis)

1. Crie um repositório **público** no GitHub e envie esta pasta.
2. O workflow `.github/workflows/build.yml` roda sozinho: testes → clippy → instalador.
3. Baixe o resultado em **Actions → último build → Artifacts**. Vêm o instalador NSIS,
   um `.exe` portátil e o `SHA256SUMS.txt`.
4. Para publicar uma versão: `git tag v0.3.0 && git push --tags`. Isso cria uma Release com os arquivos.

Sem assinatura, o Windows mostra o aviso do SmartScreen ("Mais informações → Executar assim
mesmo"). Depois da primeira Release, dá para pedir a assinatura gratuita da
[SignPath Foundation](https://signpath.org) para projetos de código aberto.

## Rodar na sua máquina (Windows)

Pré-requisitos gratuitos: [Rust](https://rustup.rs), o Visual Studio Build Tools com o
item "Desenvolvimento para desktop com C++" e o WebView2 (já vem no Windows 10 e 11).

```powershell
cargo install tauri-cli --version "^2" --locked
cargo tauri dev        # abre o app em modo desenvolvimento
cargo tauri build      # gera o instalador em target/release/bundle/nsis
cargo test -p otimiza-core
```

Algumas otimizações precisam de administrador. O app abre como usuário comum e mostra o
botão **"Abrir como administrador"** quando você quiser liberar tudo.

**Testar a medição sem jogo de verdade:** a variável de ambiente `OTIMIZA_PRESENTMON`
aponta o app para outro programa no lugar do PresentMon (usado nos testes, com um script que
imita o CSV dele).

**Sem Windows?** No Linux e no macOS o app roda em **modo simulação**: lê CPU, RAM e
processos de verdade, mas não altera nada. Para ver só a interface, abra `ui/index.html`
no navegador: ela carrega uma demonstração com dados de exemplo.

## Estrutura

```
crates/otimiza-core/      núcleo, sem interface
  catalogo.rs             otimizações, regras do vigia e perfis prontos
  config.rs               configuração do usuário (TOML) e listas de protegidos
  motor.rs                planejar → executar → mudança (com valor anterior) → reverter
  diario.rs               diário em disco para desfazer até após uma queda
  vigia.rs                regras do vigia durante a partida
  medidor.rs              CPU, RAM, processos, temperatura (só leitura)
  detector.rs             reconhece o jogo pelo nome do .exe
  jogo.rs                 análise da pasta do jogo e ajuste de streaming (v0.2)
  fps.rs                  leitura do CSV do PresentMon: FPS, 1% low, travadas, gargalo (v0.3)
  sessao.rs               partidas gravadas e comparação referência × otimizada (v0.3)
  registro.rs             log em texto com rotação (v0.3)
  sistema/windows.rs      chamadas ao Windows (registro, prioridade, energia, serviços)
  sistema/simulado.rs     sistema de mentira para testes e para rodar fora do Windows
  testes.rs               testes de ponta a ponta
src-tauri/                app: comandos, laço do vigia, bandeja do sistema
  src/medicao.rs          roda o PresentMon no processo do jogo
  licencas/               licença do PresentMon (MIT), incluída no instalador
ui/                       interface (HTML, CSS e JS puros) + demonstração (mock.js)
```

## Próximos passos (roteiro)

- **v0.4** — serviço separado para as ações de administrador (sem precisar reabrir o app),
  início junto com o Windows, uma instância só.
- **v0.5** — regras do vigia usando o FPS ao vivo (travadas → descobrir o culpado), ping e
  perda de pacotes.
- **v0.6** — beta aberto, assinatura gratuita, VirusTotal no build e publicação no winget.

## Licença

MIT. Veja `LICENSE`. O instalador inclui o PresentMon, © Intel Corporation, também sob
licença MIT (`src-tauri/licencas/PresentMon-LICENSE.txt`).
