# Otimiza Legal

Otimizador leve para jogar no Windows. Quando um jogo abre, o app aplica otimizações
**reversíveis**. Durante a partida, o **vigia** monitora o PC e corrige ou avisa. Quando
o jogo fecha, **tudo volta exatamente como estava**.

Feito em **Rust + Tauri 2**, com interface em HTML/CSS/JS puro. Código aberto (MIT), custo zero.

> **Versão 0.1 — primeira versão.** O núcleo tem 17 testes automáticos e o app completo
> já rodou em modo simulação. **Ainda não foi testado num Windows de verdade**: o primeiro
> build para Windows acontece no GitHub Actions (veja abaixo). Teste primeiro numa máquina
> sua, com um ponto de restauração criado.

## O que a v0.1 faz

| Otimização | O que muda | Precisa de admin |
|---|---|---|
| Plano de energia | Alto desempenho durante o jogo | não |
| Prioridade do jogo | Prioridade Alta via opção nativa do Windows (IFEO), sem abrir o processo do jogo | sim |
| Apps em segundo plano | Baixa a prioridade dos apps da sua lista (não fecha nada) | não |
| Windows Update e entrega | Pausa `wuauserv`, `UsoSvc` e `DoSvc` | sim |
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
4. Para publicar uma versão: `git tag v0.1.0 && git push --tags`. Isso cria uma Release com os arquivos.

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
  sistema/windows.rs      chamadas ao Windows (registro, prioridade, energia, serviços)
  sistema/simulado.rs     sistema de mentira para testes e para rodar fora do Windows
  testes.rs               testes de ponta a ponta
src-tauri/                app: comandos, laço do vigia, bandeja do sistema
ui/                       interface (HTML, CSS e JS puros) + demonstração (mock.js)
```

## Próximos passos (roteiro)

- **v0.2** — serviço separado para as ações de administrador (sem precisar reabrir o app),
  início junto com o Windows, uma instância só.
- **v0.3** — FPS e tempo de frame via ETW (método do PresentMon), regras de *stutter* e *ping*,
  e relatório de antes e depois da partida.
- **v0.4** — beta aberto, assinatura gratuita, VirusTotal no build e publicação no winget.

## Licença

MIT. Veja `LICENSE`.
