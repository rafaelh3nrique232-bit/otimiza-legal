// Demonstração: só é usado quando a interface abre fora do app (num navegador comum),
// para testar o visual sem Windows. Dentro do app de verdade, o Tauri fala com o núcleo em Rust.
(() => {
  if (window.__TAURI__) return;
  const OT = [
    ["plano_energia", "Plano de energia", "Troca para o plano Alto desempenho enquanto você joga.", "Volta para o plano que estava ativo antes.", false, false, true, ""],
    ["prioridade_jogo", "Prioridade do jogo", "Registra prioridade Alta para o .exe do jogo pela opção nativa do Windows, sem abrir o processo do jogo.", "Apaga o registro e o jogo volta à prioridade normal.", false, true, true, "Vale a partir da próxima vez que o jogo abrir."],
    ["apps_segundo_plano", "Apps em segundo plano", "Baixa a prioridade dos apps da sua lista (navegadores, sincronizadores). Não fecha nada.", "Devolve a prioridade original de cada app.", false, false, true, ""],
    ["pausar_atualizacoes", "Windows Update e entrega", "Pausa os serviços do Windows Update, do orquestrador e da otimização de entrega.", "Liga de novo os serviços que estavam rodando.", false, true, true, ""],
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
    ["plano_alterado", "Ajuste desfeito por outro programa", "O plano de energia saiu do Alto desempenho no meio da partida.", "Reaplica o plano.", "corrigir", true, true],
    ["bateria", "Notebook na bateria", "O carregador foi desconectado durante o jogo.", "Só avisa: o desempenho cai na bateria.", "avisar", false, true],
    ["temperatura", "Superaquecimento", "Algum sensor passa do limite de temperatura (quando o Windows expõe os sensores).", "Só avisa: sugere limitar o FPS e checar a ventilação.", "avisar", false, true],
    ["stutter", "Travadinhas (stutter)", "Picos no tempo de frame (leitura via ETW).", "Pausa o que estiver usando o disco.", "corrigir", true, false],
    ["ping", "Ping alto ou perda de pacotes", "Latência acima do seu normal.", "Pausa downloads em segundo plano.", "corrigir", true, false],
  ].map(([id, nome, como_percebe, correcao, padrao, pode_corrigir, disponivel]) => ({ id, nome, como_percebe, correcao, padrao, pode_corrigir, disponivel }));
  const PR = [
    { id: "leve", nome: "Leve", descricao: "Só o essencial, quase sem mexer no sistema.", otimizacoes: ["plano_energia", "pausar_atualizacoes", "notificacoes"] },
    { id: "equilibrado", nome: "Equilibrado", descricao: "O padrão: tudo que é seguro e reversível.", otimizacoes: ["plano_energia", "prioridade_jogo", "apps_segundo_plano", "pausar_atualizacoes", "memoria_espera", "notificacoes", "gpu_dedicada"] },
    { id: "competitivo", nome: "Competitivo", descricao: "Tudo ligado, inclusive os avançados.", otimizacoes: ["plano_energia", "prioridade_jogo", "apps_segundo_plano", "pausar_atualizacoes", "memoria_espera", "notificacoes", "gpu_dedicada", "modo_jogo_dvr", "rede_nagle"] },
    { id: "notebook", nome: "Notebook", descricao: "Poupa bateria e calor, sem plano de energia no máximo.", otimizacoes: ["prioridade_jogo", "apps_segundo_plano", "pausar_atualizacoes", "notificacoes", "gpu_dedicada"] },
  ];
  const aplicarPreset = (c, id) => { const p = PR.find((x) => x.id === id); if (!p) return; OT.forEach((o) => (c.otimizacoes[o.id] = p.otimizacoes.includes(o.id))); c.perfil = id; };
  const cfg = {
    perfil: "equilibrado", otimizacoes: {}, automatico: true,
    vigia: Object.fromEntries(RG.map((r) => [r.id, r.padrao])),
    limites: { cpu_app_pct: 10, cpu_app_segundos: 15, ram_pct: 90, temperatura_c: 90, ram_livre_min_pct: 15 },
    jogos: [["Counter-Strike 2", "cs2.exe"], ["Valorant", "VALORANT-Win64-Shipping.exe"], ["Fortnite", "FortniteClient-Win64-Shipping.exe"], ["League of Legends", "League of Legends.exe"]].map(([nome, exe]) => ({ nome, exe, perfil: "" })),
    apps_segundo_plano: ["chrome.exe", "msedge.exe", "OneDrive.exe", "EpicGamesLauncher.exe"],
    protegidos: ["Discord.exe", "obs64.exe", "Spotify.exe"],
  };
  aplicarPreset(cfg, "equilibrado");
  const hora = () => new Date().toLocaleTimeString("pt-BR");
  const S = {
    versao: "0.1.0 (demonstração)", cfg, perfil_equivalente: "equilibrado", catalogo: OT, regras: RG, presets: PR,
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
  };
  window.__mock = {
    invoke: async (c, a) => { if (!cmds[c]) throw new Error("comando desconhecido " + c); return cmds[c](a || {}); },
    listen: async (n, f) => { (ouvintes[n] ||= []).push(f); },
  };
})();
