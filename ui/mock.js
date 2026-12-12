// Demonstração: só é usado quando a interface abre fora do app (num navegador comum),
// para testar o visual sem Windows. Dentro do app de verdade, o Tauri fala com o núcleo em Rust.
(() => {
  if (window.__TAURI__) return;
  const OT = [
    ["plano_energia", "Plano de energia", "Troca para o plano Alto desempenho enquanto você joga.", "Volta para o plano que estava ativo antes.", false, false, true, ""],
    ["prioridade_jogo", "Prioridade do jogo", "Registra prioridade Alta para o .exe do jogo pela opção nativa do Windows, sem abrir o processo do jogo.", "Apaga o registro e o jogo volta à prioridade normal.", false, true, true, "Vale a partir da próxima vez que o jogo abrir."],
    ["apps_segundo_plano", "Apps em segundo plano", "Baixa a prioridade dos apps da sua lista (navegadores, sincronizadores). Não fecha nada.", "Devolve a prioridade original de cada app.", false, false, true, ""],
    ["pausar_atualizacoes", "Windows Update e entrega", "Pausa os serviços do Windows Update, do orquestrador e da otimização de entrega.", "Liga de novo os serviços que estavam rodando.", false, true, true, ""],
    ["pausar_indexacao", "Indexação do Windows", "Pausa o serviço de indexação de arquivos (Windows Search), que lê o disco em segundo plano e disputa com o jogo na hora de carregar texturas.", "Liga o serviço de novo ao sair do modo jogo.", false, true, true, ""],
    ["memoria_espera", "Memória em espera", "Esvazia a lista de memória em espera uma vez, só se a RAM livre estiver abaixo do limite.", "Não precisa: o Windows reconstrói o cache sozinho.", false, true, true, ""],
    ["resolucao_timer", "Resolução do timer", "Pede timer de 1 ms ao sistema.", "Libera o pedido.", false, false, false, "Em estudo: no Windows 11 o ajuste só vale para o próprio app, então ainda não ajuda o jogo."],
    ["notificacoes", "Notificações", "Silencia as notificações (toasts) do Windows durante a partida.", "Restaura a configuração anterior.", false, false, true, ""],
    ["gpu_dedicada", "GPU dedicada", "Marca o jogo para usar a placa de vídeo de alto desempenho (notebooks com duas GPUs).", "Remove a marcação.", false, false, true, "Vale a partir da próxima vez que o jogo abrir."],
    ["modo_jogo_dvr", "Modo de Jogo e gravação", "Liga o Modo de Jogo do Windows e desliga a gravação em segundo plano do Xbox Game Bar.", "Restaura os valores anteriores.", true, false, true, ""],
    ["rede_nagle", "Rede (Nagle)", "Desliga o algoritmo de Nagle nas placas de rede ativas. Ganho pequeno, só em alguns jogos online.", "Restaura os valores anteriores.", true, true, true, "Pode exigir reconectar a rede para valer."],
  ].map(([id, nome, descricao, reversao, avancado, precisa_admin, disponivel, observacao]) => ({ id, nome, descricao, reversao, avancado, precisa_admin, disponivel, observacao }));
  const RG = [
    ["app_pesado", "App pesando em segundo plano", "Um processo fora do jogo passa do limite de CPU por vários segundos seguidos.", "Baixa a prioridade dele até o fim da partida.", "corrigir", true, true],
    ["ram_cheia", "RAM quase cheia", "Memória em uso acima do limite.", "Esvazia a memória em espera (precisa de administrador) e mostra quem ocupa mais.", "corrigir", true, true],
    ["disco_disputado", "Disco disputado", "Outro programa lê ou grava muito no disco por vários segundos, atrasando o carregamento de texturas do jogo.", "Baixa a prioridade dele e mostra quem é. Se for protegido (como o antivírus), só avisa.", "corrigir", true, true],
    ["plano_alterado", "Ajuste desfeito por outro programa", "O plano de energia saiu do Alto desempenho no meio da partida.", "Reaplica o plano.", "corrigir", true, true],
    ["bateria", "Notebook na bateria", "O carregador foi desconectado durante o jogo.", "Só avisa: o desempenho cai na bateria.", "avisar", false, true],
    ["temperatura", "Superaquecimento", "Algum sensor passa do limite de temperatura (quando o Windows expõe os sensores).", "Só avisa: sugere limitar o FPS e checar a ventilação.", "avisar", false, true],
    ["stutter", "Travadinhas (stutter)", "Picos no tempo de frame (leitura via ETW).", "Pausa o que estiver usando o disco.", "corrigir", true, false],
    ["ping", "Ping alto ou perda de pacotes", "Latência acima do seu normal.", "Pausa downloads em segundo plano.", "corrigir", true, false],
  ].map(([id, nome, como_percebe, correcao, padrao, pode_corrigir, disponivel]) => ({ id, nome, como_percebe, correcao, padrao, pode_corrigir, disponivel }));
  const PR = [
    { id: "leve", nome: "Leve", descricao: "Só o essencial, quase sem mexer no sistema.", otimizacoes: ["plano_energia", "pausar_atualizacoes", "notificacoes"] },
    { id: "equilibrado", nome: "Equilibrado", descricao: "O padrão: tudo que é seguro e reversível.", otimizacoes: ["plano_energia", "prioridade_jogo", "apps_segundo_plano", "pausar_atualizacoes", "pausar_indexacao", "memoria_espera", "notificacoes", "gpu_dedicada"] },
    { id: "competitivo", nome: "Competitivo", descricao: "Tudo ligado, inclusive os avançados.", otimizacoes: ["plano_energia", "prioridade_jogo", "apps_segundo_plano", "pausar_atualizacoes", "pausar_indexacao", "memoria_espera", "notificacoes", "gpu_dedicada", "modo_jogo_dvr", "rede_nagle"] },
    { id: "notebook", nome: "Notebook", descricao: "Poupa bateria e calor, sem plano de energia no máximo.", otimizacoes: ["prioridade_jogo", "apps_segundo_plano", "pausar_atualizacoes", "pausar_indexacao", "notificacoes", "gpu_dedicada"] },
  ];
  const aplicarPreset = (c, id) => { const p = PR.find((x) => x.id === id); if (!p) return; OT.forEach((o) => (c.otimizacoes[o.id] = p.otimizacoes.includes(o.id))); c.perfil = id; };
  const cfg = {
    perfil: "equilibrado", otimizacoes: {}, automatico: true,
    vigia: Object.fromEntries(RG.map((r) => [r.id, r.padrao])),
    limites: { cpu_app_pct: 10, cpu_app_segundos: 15, ram_pct: 90, temperatura_c: 90, ram_livre_min_pct: 15, disco_mb_s: 40, disco_segundos: 10 },
    jogos: [["Counter-Strike 2", "cs2.exe"], ["Valorant", "VALORANT-Win64-Shipping.exe"], ["Fortnite", "FortniteClient-Win64-Shipping.exe"], ["League of Legends", "League of Legends.exe"]].map(([nome, exe]) => ({ nome, exe, perfil: "", caminho: "" })),
    apps_segundo_plano: ["chrome.exe", "msedge.exe", "OneDrive.exe", "EpicGamesLauncher.exe"],
    protegidos: ["Discord.exe", "obs64.exe", "Spotify.exe"],
  };
  cfg.jogos[0].caminho = "D:\\SteamLibrary\\steamapps\\common\\Counter-Strike Global Offensive\\game\\bin\\win64\\cs2.exe";
  cfg.jogos.push({ nome: "Hogwarts Legacy", exe: "HogwartsLegacy-Win64-Shipping.exe", perfil: "", caminho: "E:\\Jogos\\Hogwarts Legacy\\Phoenix\\Binaries\\Win64\\HogwartsLegacy-Win64-Shipping.exe" });
  aplicarPreset(cfg, "equilibrado");
  let ajustado = 0;
  const analiseHogwarts = () => ({
    nome: "Hogwarts Legacy", exe: cfg.jogos[4].caminho, pasta: "E:\\Jogos\\Hogwarts Legacy", motor: "Unreal Engine (projeto Phoenix)", anticheat: null, ajustes_ativos: ajustado ? 1 : 0,
    streaming: { ini: "C:\\Users\\Rafael\\AppData\\Local\\Hogwarts Legacy\\Saved\\Config\\WindowsNoEditor\\Engine.ini", ini_existe: true, pool_atual_mb: ajustado || null, pool_sugerido_mb: 4096, ajustado_pelo_app: !!ajustado, bloqueado: null },
    verificacoes: [
      { id: "disco", titulo: "Disco do jogo", status: "problema", texto: "O jogo está instalado num HD. É a causa mais comum de texturas atrasadas.", dica: "Mover o jogo para um SSD é o que mais ajuda. Na Steam: botão direito no jogo → Propriedades → Arquivos instalados → Mover pasta de instalação." },
      { id: "espaco", titulo: "Espaço livre", status: "atencao", texto: "38,2 GB livres em E:\\ (8%).", dica: "Com o disco quase cheio, o Windows, o cache de shaders e o streaming de texturas ficam mais lentos. Deixe pelo menos 15% livre." },
      { id: "vram", titulo: "Memória de vídeo", status: "ok", texto: "NVIDIA GeForce RTX 3060 Ti com 8,0 GB de VRAM.", dica: null },
      { id: "ram", titulo: "Memória RAM", status: "ok", texto: "15,9 GB de RAM.", dica: null },
      { id: "anticheat", titulo: "Proteção anti-cheat", status: "info", texto: "Nenhum anti-cheat encontrado na pasta do jogo.", dica: null },
      { id: "motor", titulo: "Motor do jogo", status: "info", texto: "Unreal Engine (projeto Phoenix)", dica: null },
      { id: "shaders", titulo: "Cache de shaders", status: "ok", texto: "1874 MB no total (DirectX: 412 MB · NVIDIA DirectX: 1462 MB).", dica: "Não limpe esse cache (na Limpeza de Disco, desmarque \"Cache de sombreador DirectX\"). Depois de atualizar o driver de vídeo, as primeiras partidas recompilam os shaders e podem travar um pouco: é normal." },
      { id: "hags", titulo: "Agendamento de GPU por hardware", status: "info", texto: "Desligado.", dica: "Em placas recentes pode reduzir travadinhas. Para testar: Configurações → Sistema → Tela → Elementos gráficos → Alterar configurações gráficas padrão. Exige reiniciar; compare ligado e desligado." },
    ],
  });
  const analiseCs2 = () => ({
    nome: "Counter-Strike 2", exe: cfg.jogos[0].caminho, pasta: "D:\\SteamLibrary\\steamapps\\common\\Counter-Strike Global Offensive", motor: "Source 2", anticheat: null, ajustes_ativos: 0, streaming: null,
    verificacoes: [
      { id: "disco", titulo: "Disco do jogo", status: "ok", texto: "O jogo está num SSD.", dica: null },
      { id: "espaco", titulo: "Espaço livre", status: "ok", texto: "212,5 GB livres em D:\\ (45%).", dica: null },
      { id: "steam_shader", titulo: "Pré-cache de shaders da Steam", status: "ok", texto: "318 MB baixados para este jogo.", dica: null },
      { id: "streaming", titulo: "Streaming de texturas", status: "info", texto: "Este motor não tem um ajuste de streaming seguro por arquivo. Valem os ajustes do Windows e as dicas acima.", dica: null },
    ],
  });
  const hora = () => new Date().toLocaleTimeString("pt-BR");
  const S = {
    versao: "0.2.0 (demonstração)", cfg, perfil_equivalente: "equilibrado", catalogo: OT, regras: RG, presets: PR,
    metricas: { cpu_pct: 37, ram_pct: 71, ram_livre_pct: 29, ram_usada_mb: 11620, ram_total_mb: 16310, processos: 142, temperatura_max_c: 68 },
    jogo: { nome: "Counter-Strike 2", exe: "cs2.exe", pid: 9120, caminho: "C:\\Jogos\\cs2.exe", perfil: "" },
    ativo: false, admin: false, simulado: true, pendentes: 0, resultados: [], eventos: [],
    historico: [{ quando: "09/12 21:14", titulo: "Modo jogo desligado — o jogo fechou", linhas: ["plano de energia voltou para Equilibrado", "chrome.exe voltou para prioridade normal"] }],
  };
  const ouvintes = {};
  const emitir = (n, p) => (ouvintes[n] || []).forEach((f) => f({ payload: p }));
  const copia = () => JSON.parse(JSON.stringify(S));
  setInterval(() => {
    const a = S.ativo;
    S.metricas.cpu_pct = Math.round((a ? 55 : 30) + Math.random() * 10);
    S.metricas.ram_pct = Math.round((a ? 62 : 71) + Math.random() * 3);
    if (a && S.eventos.length < 3 && Math.random() < 0.4) {
      const opcoes = [
        { regra: "app_pesado", nivel: "corrigido", mensagem: "chrome.exe usou 14% da CPU por 15s — prioridade reduzida até o fim da partida" },
        { regra: "temperatura", nivel: "info", mensagem: "Temperatura em 74 °C, dentro do normal." },
        { regra: "bateria", nivel: "aviso", mensagem: "Notebook na bateria: o Windows limita o desempenho." },
      ];
      const e = { hora: hora(), ...opcoes[S.eventos.length] };
      S.eventos.unshift(e);
      emitir("eventos", [e]);
    }
    emitir("estado", copia());
  }, 2000);
  const ligadas = () => OT.filter((o) => o.disponivel && S.cfg.otimizacoes[o.id]);
  const cmds = {
    estado: () => copia(),
    salvar_config: ({ cfg }) => { S.cfg = cfg; return copia(); },
    aplicar_preset: ({ id }) => { aplicarPreset(S.cfg, id); return copia(); },
    previa: () => ligadas().map((o) => ({ id: o.id, nome: o.nome, linhas: o.precisa_admin && !S.admin ? [] : [o.id === "plano_energia" ? "Plano de energia: Equilibrado → Alto desempenho" : o.descricao], aviso: o.precisa_admin && !S.admin ? "precisa abrir o app como administrador" : o.observacao || null })),
    entrar_em_campo: () => {
      S.ativo = true; S.eventos = [];
      S.resultados = ligadas().map((o) => o.precisa_admin && !S.admin
        ? { id: o.id, nome: o.nome, status: "pulado", detalhe: "precisa abrir o app como administrador" }
        : { id: o.id, nome: o.nome, status: "aplicado", detalhe: "1 ajuste(s)" });
      S.pendentes = S.resultados.filter((r) => r.status === "aplicado").length;
      S.historico.unshift({ quando: new Date().toLocaleString("pt-BR").slice(0, 16), titulo: "Modo jogo ligado (manual) — Counter-Strike 2", linhas: S.resultados.map((r) => `${r.nome}: ${r.status} — ${r.detalhe}`) });
      return copia();
    },
    sair_do_modo_jogo: () => { S.ativo = false; S.resultados = []; S.pendentes = 0; S.historico.unshift({ quando: new Date().toLocaleString("pt-BR").slice(0, 16), titulo: "Modo jogo desligado — pelo botão", linhas: ["plano de energia voltou para Equilibrado"] }); return copia(); },
    processos: () => [["chrome.exe", 6.2, 1450], ["Discord.exe", 1.1, 380], ["OneDrive.exe", 0.4, 120], ["Spotify.exe", 0.8, 260], ["cs2.exe", 41, 3900]].map(([nome, cpu_pct, ram_mb], i) => ({ pid: 100 + i, nome, exe: null, cpu_pct, ram_mb })),
    limpar_historico: () => { S.historico = []; return copia(); },
    reabrir_como_admin: () => { S.admin = true; return null; },
    analisar_jogo: ({ exe }) => (exe.includes("Hogwarts") ? analiseHogwarts() : analiseCs2()),
    aplicar_streaming: ({ poolMb }) => { ajustado = poolMb; return analiseHogwarts(); },
    desfazer_ajustes_jogo: () => { ajustado = 0; return analiseHogwarts(); },
    escolher_exe: () => cfg.jogos[4].caminho,
  };
  window.__mock = {
    invoke: async (c, a) => { if (!cmds[c]) throw new Error("comando desconhecido " + c); return cmds[c](a || {}); },
    listen: async (n, f) => { (ouvintes[n] ||= []).push(f); },
  };
})();
