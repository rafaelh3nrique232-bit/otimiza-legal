// Otimiza Legal — interface. Conversa com o núcleo em Rust pelos comandos do Tauri.
// Sem framework e sem build: HTML, CSS e JS puros, para o app continuar leve.
(() => {
  "use strict";
  const T = window.__TAURI__;
  const invoke = T ? T.core.invoke : window.__mock.invoke;
  const listen = T ? T.event.listen : window.__mock.listen;
  const $ = (s) => document.querySelector(s);
  const el = (tag, props = {}, ...filhos) => {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (k === "class") e.className = v;
      else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
      else if (v !== false && v != null) e.setAttribute(k, v === true ? "" : v);
    }
    for (const f of filhos.flat()) if (f != null) e.append(f instanceof Node ? f : document.createTextNode(String(f)));
    return e;
  };

  let E = null; // último estado recebido do núcleo
  let ocupado = false;

  function toast(msg) {
    const t = $("#toast");
    t.textContent = msg;
    t.classList.add("ver");
    clearTimeout(toast.t);
    toast.t = setTimeout(() => t.classList.remove("ver"), 3200);
  }

  async function chamar(cmd, args) {
    try {
      return await invoke(cmd, args);
    } catch (e) {
      toast(String(e));
      throw e;
    }
  }

  // ---------- Navegação ----------
  function tela(nome) {
    document.querySelectorAll("nav button").forEach((b) => b.setAttribute("aria-selected", b.dataset.tela === nome));
    document.querySelectorAll(".tela").forEach((s) => s.classList.toggle("mostrar", s.id === "t-" + nome));
    $("main").scrollTop = 0;
    if (nome === "relatorios") carregarSessoes();
  }
  $("nav").addEventListener("click", (e) => {
    const b = e.target.closest("button[data-tela]");
    if (b) tela(b.dataset.tela);
  });

  // ---------- Desenho ----------
  // O painel é redesenhado a cada leitura; as telas de configuração só quando algo
  // nelas mudou, para não tirar o foco de quem está escolhendo ou digitando.
  let assinatura = "";
  function render(est) {
    const antes = E;
    E = est;
    renderLateral();
    renderPainel();
    const nova = JSON.stringify([est.cfg, est.ativo, est.admin]);
    if (nova !== assinatura) {
      assinatura = nova;
      renderOtimizacoes();
      renderVigia();
      renderJogos();
      renderListas();
      renderSeletorPasta();
    }
    if (!antes || antes.historico.length !== est.historico.length || antes.historico[0]?.quando !== est.historico[0]?.quando) {
      renderHistorico();
      if ($("#t-relatorios").classList.contains("mostrar")) carregarSessoes();
    }
    $("#pastaLogs").textContent = est.pasta_logs ? `Pasta de logs e partidas: ${est.pasta_logs}` : "";
  }

  function renderLateral() {
    const p = $("#sidePe");
    p.replaceChildren(...[
      E.simulado ? el("span", { class: "selo sim" }, "Modo simulação: nada é alterado") : null,
      el("span", { class: "selo" + (E.admin ? " ok" : "") }, E.admin ? "Administrador: tudo liberado" : "Usuário comum"),
      E.admin || E.simulado ? null : el("button", { onclick: reabrirAdmin }, "Abrir como administrador"),
      el("span", {}, `Versão ${E.versao}`),
    ].filter(Boolean));
  }

  const fmt = (n, d = 0) => Number(n).toLocaleString("pt-BR", { maximumFractionDigits: d, minimumFractionDigits: d });

  function renderPainel() {
    const j = E.jogo;
    const ref = E.sessao_tipo === "referencia";
    $("#jogoRotulo").textContent = ref ? "Medindo referência: nada foi alterado" : E.ativo ? "Modo jogo ligado" : j ? "Jogo detectado" : "Aguardando um jogo";
    $("#medirRef").hidden = E.ativo;
    $("#jogoNome").textContent = j ? j.nome : E.ativo ? "Sem jogo detectado" : "Nenhum jogo da lista aberto";
    $("#jogoSub").textContent = E.ativo
      ? `${E.pendentes} ajuste(s) ativo(s) · tudo volta ao normal ao sair`
      : E.cfg.automatico
        ? "Abra um jogo da lista e o app entra em campo sozinho."
        : "Modo automático desligado: use o botão quando quiser.";
    $("#campo").classList.toggle("ativo", E.ativo);
    const go = $("#go");
    go.textContent = E.ativo ? (ref ? "Parar medição" : "Sair do modo jogo") : "Entrar em campo";
    go.classList.toggle("ativo", E.ativo);
    go.disabled = ocupado;
    $("#auto").checked = E.cfg.automatico;
    document.body.classList.toggle("ativo-tudo", E.ativo);

    const m = E.metricas;
    const med = [
      ["CPU em uso", fmt(m.cpu_pct) + "%", m.cpu_pct],
      ["RAM em uso", fmt(m.ram_pct) + "%", m.ram_pct, `${fmt(m.ram_usada_mb / 1024, 1)} de ${fmt(m.ram_total_mb / 1024, 1)} GB`],
      ["FPS", E.fps ? fmt(E.fps.fps_medio) : "—", E.fps ? Math.min(100, E.fps.fps_medio / 2.4) : 0, E.fps ? null : "aparece com o modo jogo ligado"],
      ["Temperatura", m.temperatura_max_c != null ? fmt(m.temperatura_max_c) + " °C" : "—", m.temperatura_max_c ?? 0, m.temperatura_max_c == null ? "sensor não exposto" : null],
    ];
    $("#medidores").replaceChildren(...med.map(([r, v, p, extra]) =>
      el("div", { class: "m", title: extra || "" }, el("small", {}, r), el("b", {}, v), el("div", { class: "barra-m" }, el("i", { style: `width:${Math.max(0, Math.min(100, p))}%` })))));

    const gargalo = { gpu: "placa de vídeo (normal em jogo pesado)", cpu: "processador" };
    $("#fpsLinha").textContent = E.fps
      ? `1% low ${fmt(E.fps.fps_1_low)} · ${E.fps.travadas} travada(s) nos últimos 3 s` + (E.fps.gargalo ? ` · limitado pela ${gargalo[E.fps.gargalo]}` : "")
      : E.ativo ? (E.fps_status || "") : "O FPS é medido pelo PresentMon (Intel) quando o modo jogo liga com um jogo aberto.";

    const res = $("#resultados");
    if (!E.resultados.length) res.replaceChildren(el("li", {}, el("span", { class: "pt" }), el("span", {}, E.ativo ? "Nada foi preciso mudar." : "Quando o modo jogo ligar, cada otimização aparece aqui com o resultado.")));
    else res.replaceChildren(...E.resultados.map((r) => el("li", {}, el("span", { class: "pt " + r.status }), el("span", {}, el("b", {}, r.nome), el("small", {}, rotuloStatus(r.status) + " · " + r.detalhe)))));

    const feed = $("#feed");
    if (!E.eventos.length) feed.replaceChildren(el("p", { class: "vazio" }, E.ativo ? "Tudo tranquilo até agora." : "O vigia começa a olhar quando o modo jogo liga."));
    else feed.replaceChildren(...E.eventos.map((e) => el("div", { class: e.nivel }, el("time", {}, e.hora), el("span", {}, e.mensagem))));
  }

  const rotuloStatus = (s) => ({ aplicado: "aplicado", parcial: "parcial", nada: "nada a fazer", pulado: "pulado", erro: "erro" })[s] || s;

  function renderOtimizacoes() {
    const atual = E.cfg.perfil === "personalizado" ? null : E.cfg.perfil;
    $("#presets").replaceChildren(
      ...E.presets.map((p) => el("button", { role: "radio", "aria-checked": String(atual === p.id), onclick: () => usarPreset(p.id) }, p.nome)),
      el("button", { role: "radio", "aria-checked": String(!atual), onclick: () => salvar((c) => (c.perfil = "personalizado")) }, "Personalizado")
    );
    const pr = E.presets.find((p) => p.id === atual);
    $("#presetNota").textContent = (pr ? pr.descricao + " Mexa em qualquer item para personalizar." : "Você escolhe cada item.") +
      (E.ativo ? " Mudanças valem na próxima vez que o modo jogo ligar." : "");
    $("#otimizacoes").replaceChildren(...E.catalogo.map((o) => {
      const tags = [
        o.avancado ? el("span", { class: "tag" }, "Avançado") : null,
        o.precisa_admin ? el("span", { class: "tag adm" }, "Precisa de administrador") : null,
        !o.disponivel ? el("span", { class: "tag na" }, "Em breve") : null,
      ];
      const sw = el("input", { type: "checkbox", class: "sw", "aria-label": o.nome, checked: !!E.cfg.otimizacoes[o.id] && o.disponivel, disabled: !o.disponivel });
      sw.addEventListener("change", () => salvar((c) => { c.otimizacoes[o.id] = sw.checked; c.perfil = "personalizado"; }));
      return el("label", { class: "item" + (o.disponivel ? "" : " off") },
        el("span", {}, el("b", {}, o.nome), ...tags, el("p", {}, o.descricao + " " + o.reversao), o.observacao ? el("p", {}, o.observacao) : null),
        sw);
    }));
  }

  function renderVigia() {
    const modos = [["corrigir", "Corrigir"], ["avisar", "Só avisar"], ["desligado", "Desligado"]];
    $("#regras").replaceChildren(...E.regras.map((r) => {
      const atual = E.cfg.vigia[r.id];
      const seg = el("div", { class: "seg", role: "group", "aria-label": r.nome },
        ...modos.map(([m, rot]) => el("button", {
          "aria-pressed": String(r.disponivel && atual === m),
          disabled: !r.disponivel || (m === "corrigir" && !r.pode_corrigir),
          onclick: () => salvar((c) => (c.vigia[r.id] = m)),
        }, rot)));
      return el("div", { class: "item" + (r.disponivel ? "" : " off") },
        el("span", {}, el("b", {}, r.nome), r.disponivel ? null : el("span", { class: "tag na" }, "Em breve"),
          el("p", {}, r.como_percebe), el("p", {}, "Correção: " + r.correcao)),
        seg);
    }));
    const L = E.cfg.limites;
    const campos = [
      ["cpu_app_pct", "CPU de um app em segundo plano (%)", 1, 100],
      ["cpu_app_segundos", "…por quantos segundos seguidos", 2, 300],
      ["ram_pct", "RAM em uso para alertar (%)", 50, 99],
      ["temperatura_c", "Temperatura para alertar (°C)", 60, 105],
      ["ram_livre_min_pct", "Esvaziar memória se RAM livre abaixo de (%)", 1, 50],
      ["disco_mb_s", "Disco de outro programa para agir (MB/s)", 5, 1000],
      ["disco_segundos", "…por quantos segundos seguidos", 2, 300],
    ];
    if (document.activeElement && document.activeElement.closest("#limites")) return; // não atrapalhar quem está digitando
    $("#limites").replaceChildren(...campos.map(([k, rot, min, max]) => {
      const i = el("input", { type: "number", min, max, value: L[k], id: "lim-" + k });
      i.addEventListener("change", () => {
        const v = Math.min(max, Math.max(min, Number(i.value) || min));
        salvar((c) => (c.limites[k] = k.endsWith("_segundos") ? Math.round(v) : v));
      });
      return el("label", { for: "lim-" + k }, rot, i);
    }));
  }

  function renderJogos() {
    const opcoes = [["", "Perfil geral"], ...E.presets.map((p) => [p.id, p.nome])];
    $("#jogos").replaceChildren(...E.cfg.jogos.map((g, i) => {
      const sel = el("select", { "aria-label": "Perfil de " + g.nome }, ...opcoes.map(([v, r]) => el("option", { value: v, selected: g.perfil === v }, r)));
      sel.addEventListener("change", () => salvar((c) => (c.jogos[i].perfil = sel.value)));
      return el("div", { class: "item" },
        el("span", {}, el("b", {}, g.nome), el("p", {}, g.exe)),
        el("span", { class: "barra" }, sel, el("button", { class: "btn sec", onclick: () => salvar((c) => c.jogos.splice(i, 1)) }, "Remover")));
    }));
  }

  function renderListas() {
    const tags = (chave, alvo) => $(alvo).replaceChildren(...E.cfg[chave].map((n, i) =>
      el("span", {}, n, el("button", { "aria-label": "Remover " + n, onclick: () => salvar((c) => c[chave].splice(i, 1)) }, "×"))));
    tags("apps_segundo_plano", "#listaApps");
    tags("protegidos", "#listaProt");
    tags("apps_congelar", "#listaCongelar");
  }

  function renderHistorico() {
    const h = $("#historico");
    if (!E.historico.length) return h.replaceChildren(el("p", { class: "vazio" }, "Nada por aqui ainda."));
    h.replaceChildren(...E.historico.map((r) => el("details", {},
      el("summary", {}, el("time", {}, r.quando), r.titulo),
      el("ul", {}, ...(r.linhas.length ? r.linhas : ["sem alterações"]).map((l) => el("li", {}, l))))));
  }

  // ---------- Pasta do jogo ----------
  let exeEscolhido = null; // .exe escolhido na mão (fora da lista)
  function renderSeletorPasta() {
    const sel = $("#pastaJogo");
    const atual = sel.value;
    const jogos = [...E.cfg.jogos].sort((a, b) => (b.caminho ? 1 : 0) - (a.caminho ? 1 : 0));
    const opts = jogos.map((g) => el("option", { value: g.caminho || "", disabled: !g.caminho },
      g.caminho ? g.nome : `${g.nome} (abra o jogo uma vez com o app ligado)`));
    if (exeEscolhido && !E.cfg.jogos.some((g) => g.caminho === exeEscolhido)) opts.unshift(el("option", { value: exeEscolhido }, exeEscolhido.split(/[\\/]/).pop()));
    sel.replaceChildren(...opts);
    const alvo = exeEscolhido || atual;
    if (alvo && [...sel.options].some((o) => o.value === alvo && !o.disabled)) sel.value = alvo;
    else { const prim = [...sel.options].find((o) => !o.disabled); if (prim) sel.value = prim.value; }
    $("#analisar").disabled = !sel.value;
  }

  const rotSt = { ok: "OK", atencao: "Atenção", problema: "Problema", info: "Info" };
  function renderAnalise(a) {
    const n = (st) => a.verificacoes.filter((v) => v.status === st).length;
    const partes = [];
    if (n("problema")) partes.push(`${n("problema")} problema(s)`);
    if (n("atencao")) partes.push(`${n("atencao")} ponto(s) de atenção`);
    const resumo = partes.length ? partes.join(" e ") : "Nada preocupante encontrado.";
    const ordem = { problema: 0, atencao: 1, ok: 2, info: 3 };
    const verifs = [...a.verificacoes].sort((x, y) => ordem[x.status] - ordem[y.status]);
    const filhos = [
      el("div", { class: "cab-jogo" }, el("h2", {}, a.nome), el("span", {}, `${a.motor} · ${resumo}`), el("small", {}, a.pasta)),
    ];
    if (a.streaming) filhos.push(cardStreaming(a));
    else if (a.ajustes_ativos) filhos.push(el("button", { class: "btn sec", onclick: () => desfazerJogo(a) }, "Desfazer ajustes deste jogo"));
    filhos.push(el("div", { class: "verifs" }, ...verifs.map((v) => el("div", { class: "verif" },
      el("span", { class: "selo-st " + v.status }, rotSt[v.status]),
      el("div", {}, el("b", {}, v.titulo), el("p", {}, v.texto), v.dica ? el("p", { class: "dica" }, v.dica) : null)))));
    $("#analise").replaceChildren(el("div", { style: "display:grid;gap:14px" }, ...filhos));
  }

  function cardStreaming(a) {
    const s = a.streaming;
    const atual = s.pool_atual_mb ? `${s.pool_atual_mb} MB` : "padrão do jogo";
    const corpo = [
      el("h2", {}, "Streaming de texturas (Unreal Engine)"),
      el("p", { class: "nota" }, "Define quanta memória de vídeo o jogo reserva para texturas. Pouca memória faz as texturas chegarem atrasadas ou borradas; demais pode causar travadas. A sugestão é metade da sua VRAM."),
      el("p", {}, `Valor atual: ${atual}` + (s.ajustado_pelo_app ? " · ajustado pelo Otimiza Legal" : "")),
    ];
    if (s.bloqueado) corpo.push(el("div", { class: "bloq" }, s.bloqueado));
    else {
      const inp = el("input", { type: "number", min: 512, max: 16384, step: 256, value: s.pool_atual_mb || s.pool_sugerido_mb || 2048, id: "poolMb" });
      corpo.push(el("div", { class: "linha" },
        el("label", { for: "poolMb" }, "Memória para texturas (MB)", inp),
        el("button", { class: "btn", onclick: async () => {
          const v = Math.round(Number(inp.value));
          if (!(v >= 512 && v <= 16384)) return toast("Escolha um valor entre 512 e 16384 MB.");
          renderAnalise(await chamar("aplicar_streaming", { exe: a.exe, poolMb: v }));
          toast("Ajuste aplicado. Vale na próxima vez que o jogo abrir.");
        } }, s.ajustado_pelo_app ? "Atualizar ajuste" : "Aplicar ajuste"),
        s.pool_sugerido_mb ? el("button", { class: "btn sec", onclick: () => (inp.value = s.pool_sugerido_mb) }, `Usar sugestão (${s.pool_sugerido_mb} MB)`) : null));
      corpo.push(el("p", { class: "nota" }, "Mexe só no arquivo de configuração do usuário, nunca na instalação. O conteúdo original fica guardado."));
    }
    if (a.ajustes_ativos) corpo.push(el("button", { class: "btn sec", onclick: () => desfazerJogo(a) }, "Desfazer e voltar ao original"));
    if (s.ini) corpo.push(el("code", {}, s.ini));
    return el("div", { class: "stream" }, ...corpo);
  }

  async function desfazerJogo(a) {
    renderAnalise(await chamar("desfazer_ajustes_jogo", { exe: a.exe }));
    toast("Ajustes do jogo desfeitos: tudo voltou ao original.");
  }

  async function analisar() {
    const exe = $("#pastaJogo").value;
    if (!exe) return;
    $("#analise").replaceChildren(el("p", { class: "vazio" }, "Analisando a pasta do jogo…"));
    try { renderAnalise(await chamar("analisar_jogo", { exe })); }
    catch (e) { $("#analise").replaceChildren(el("p", { class: "vazio" }, String(e))); }
  }
  $("#analisar").addEventListener("click", analisar);
  $("#pastaJogo").addEventListener("change", () => { $("#analisar").disabled = !$("#pastaJogo").value; });
  $("#escolherExe").addEventListener("click", async () => {
    const exe = await chamar("escolher_exe");
    if (!exe) return;
    exeEscolhido = exe;
    renderSeletorPasta();
    analisar();
  });

  // ---------- Relatórios ----------
  let sessoes = [];
  let textoRelatorio = "";
  const dur = (s) => (s >= 60 ? `${Math.floor(s / 60)} min ${String(s % 60).padStart(2, "0")} s` : `${s} s`);
  const nOuTraco = (v, c = 0) => (v == null ? "—" : fmt(v, c));

  async function carregarSessoes() {
    sessoes = await chamar("listar_sessoes");
    const tb = $("#sessoes");
    if (!sessoes.length) {
      tb.replaceChildren(el("tr", {}, el("td", { colspan: 8, class: "vazio" }, "Nenhuma partida gravada ainda. Ligue o modo jogo com um jogo aberto.")));
    } else {
      tb.replaceChildren(...sessoes.map((x) => el("tr", { "data-id": x.id },
        el("td", {}, x.inicio), el("td", {}, x.jogo),
        el("td", {}, el("span", { class: "tipo " + x.tipo }, x.tipo === "referencia" ? "Referência" : "Otimizada")),
        el("td", { class: "num" }, dur(x.duracao_s)),
        el("td", { class: "num" }, nOuTraco(x.fps_medio)), el("td", { class: "num" }, nOuTraco(x.fps_1_low)),
        el("td", { class: "num" }, nOuTraco(x.travadas_min, 1)),
        el("td", {}, el("button", { class: "mini", onclick: () => verSessao(x.id) }, "Ver"),
          el("button", { class: "mini", onclick: async () => { sessoes = await chamar("apagar_sessao", { id: x.id }); carregarSessoes(); $("#detalheSessao").replaceChildren(); } }, "Apagar")))));
    }
    const opcoes = (tipo) => sessoes.filter((x) => x.tipo === tipo).map((x) => el("option", { value: x.id }, `${x.inicio} · ${x.jogo}` + (x.fps_medio ? ` · ${fmt(x.fps_medio)} FPS` : "")));
    const sr = $("#selRef"), so = $("#selOtim");
    const [vr, vo] = [sr.value, so.value];
    sr.replaceChildren(...opcoes("referencia"));
    so.replaceChildren(...opcoes("otimizada"));
    if (vr && [...sr.options].some((o) => o.value === vr)) sr.value = vr;
    if (vo && [...so.options].some((o) => o.value === vo)) so.value = vo;
    // Sugere a otimizada mais recente do mesmo jogo da referência escolhida.
    if (!vo && sr.value) {
      const jogo = sessoes.find((x) => x.id === sr.value)?.jogo;
      const par = sessoes.find((x) => x.tipo === "otimizada" && x.jogo === jogo);
      if (par) so.value = par.id;
    }
    $("#comparar").disabled = !(sr.value && so.value);
    if (!sr.options.length || !so.options.length) {
      $("#resultadoComp").replaceChildren(el("p", { class: "nota" }, "Para comparar, você precisa de pelo menos uma partida de referência e uma otimizada."));
    }
  }

  $("#selRef").addEventListener("change", () => ($("#comparar").disabled = !($("#selRef").value && $("#selOtim").value)));
  $("#selOtim").addEventListener("change", () => ($("#comparar").disabled = !($("#selRef").value && $("#selOtim").value)));

  $("#comparar").addEventListener("click", async () => {
    const c = await chamar("comparar_sessoes", { referencia: $("#selRef").value, otimizada: $("#selOtim").value });
    const classe = c.veredito.startsWith("As otimizações ajudaram") ? "bom" : c.veredito.startsWith("Ficou pior") ? "ruim" : "";
    $("#resultadoComp").replaceChildren(
      el("p", { class: "veredito " + classe }, c.veredito),
      el("div", { class: "scroll" }, el("table", { class: "tab-comp" },
        el("thead", {}, el("tr", {}, el("th", {}, "Métrica"), el("th", {}, "Referência"), el("th", {}, "Otimizada"), el("th", {}, "Diferença"))),
        el("tbody", {}, ...c.linhas.map((l) => el("tr", {}, el("td", {}, l.metrica), el("td", {}, l.referencia), el("td", {}, l.otimizada),
          el("td", { class: l.melhorou === true ? "mais" : l.melhorou === false ? "menos" : "" }, l.diferenca)))))),
      ...c.avisos.map((a) => el("p", { class: "aviso-comp" }, a)));
    const ref = sessoes.find((x) => x.id === $("#selRef").value), otm = sessoes.find((x) => x.id === $("#selOtim").value);
    textoRelatorio = [`Otimiza Legal ${E.versao} — comparação`, `Referência: ${ref?.inicio} · ${ref?.jogo} · ${dur(ref?.duracao_s || 0)}`,
      `Otimizada: ${otm?.inicio} · ${otm?.jogo} · perfil ${otm?.perfil} · ${dur(otm?.duracao_s || 0)}`, `Resultado: ${c.veredito}`,
      ...c.linhas.map((l) => `- ${l.metrica}: ${l.referencia} → ${l.otimizada} (${l.diferenca})`), ...c.avisos.map((a) => `Aviso: ${a}`)].join("\n");
  });

  async function verSessao(id) {
    const x = await chamar("ver_sessao", { id });
    document.querySelectorAll("#sessoes tr").forEach((tr) => tr.classList.toggle("sel", tr.dataset.id === id));
    const f = x.fps;
    const fig = el("div", { class: "grafico" });
    $("#detalheSessao").replaceChildren(el("div", { class: "card" },
      el("h2", {}, `${x.jogo} · ${x.inicio}`),
      el("p", { class: "nota" }, `${x.tipo === "referencia" ? "Referência (sem otimizar)" : "Otimizada, perfil " + x.perfil} · ${dur(x.duracao_s)} · CPU média ${fmt(x.cpu_medio)}% · RAM média ${fmt(x.ram_medio)}%` +
        (x.temp_max != null ? ` · temperatura máxima ${fmt(x.temp_max)} °C` : "")),
      f ? el("p", {}, `FPS médio ${fmt(f.fps_medio)} · 1% low ${fmt(f.fps_1_low)} · quadro mais lento (p99) ${fmt(f.frametime_p99_ms, 1)} ms · ${f.travadas} travadas em ${fmt(f.quadros)} quadros` +
        (f.gpu_ocupada_pct != null ? ` · placa de vídeo ocupada ${fmt(f.gpu_ocupada_pct)}% do tempo` : "")) : el("p", { class: "nota" }, "Sem FPS medido nesta partida."),
      el("div", { class: "legenda" }, el("span", {}, el("i", { style: "background:var(--azul)" }), "FPS"), el("span", {}, el("i", { style: "background:var(--ciano)" }), "1% low"), el("span", {}, el("i", { style: "background:#9aa7c4" }), "CPU % (escala da direita)")),
      fig,
      x.eventos.length ? el("details", {}, el("summary", {}, `O que aconteceu (${x.eventos.length})`), el("ul", { class: "nota" }, ...x.eventos.map((e) => el("li", {}, e)))) : null));
    desenharGrafico(fig, x.amostras);
    textoRelatorio = [`Otimiza Legal ${E.versao} — partida`, `${x.jogo} · ${x.inicio} · ${x.tipo} · perfil ${x.perfil} · ${dur(x.duracao_s)}`,
      f ? `FPS médio ${fmt(f.fps_medio)} | 1% low ${fmt(f.fps_1_low)} | p99 ${fmt(f.frametime_p99_ms, 1)} ms | ${f.travadas} travadas | gargalo: ${f.gargalo || "?"}` : "Sem FPS medido",
      `CPU média ${fmt(x.cpu_medio)}% | RAM média ${fmt(x.ram_medio)}%`, `Otimizações: ${x.otimizacoes.join(", ") || "nenhuma"}`, ...x.eventos.slice(0, 40)].join("\n");
  }

  function desenharGrafico(box, amostras) {
    const svgNS = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(svgNS, "svg");
    box.append(svg);
    const desenhar = () => {
      const W = box.clientWidth, H = box.clientHeight;
      if (!W || !amostras.length) return;
      const m = { l: 40, r: 40, t: 10, b: 24 };
      const tMax = Math.max(1, amostras[amostras.length - 1].t);
      const fpsMax = Math.max(30, ...amostras.map((a) => a.fps || 0)) * 1.1;
      const x = (t) => m.l + (t / tMax) * (W - m.l - m.r);
      const y = (v, max) => H - m.b - (v / max) * (H - m.t - m.b);
      const linha = (sel, max) => {
        let d = "", aberto = false;
        for (const a of amostras) {
          const v = sel(a);
          if (v == null) { aberto = false; continue; }
          d += `${aberto ? "L" : "M"}${x(a.t).toFixed(1)},${y(v, max).toFixed(1)}`;
          aberto = true;
        }
        return d;
      };
      const ticks = [0, 0.25, 0.5, 0.75, 1].map((k) => Math.round(fpsMax * k / 10) * 10);
      const curto = W < 520;
      svg.innerHTML =
        ticks.map((v) => `<line x1="${m.l}" x2="${W - m.r}" y1="${y(v, fpsMax)}" y2="${y(v, fpsMax)}" stroke="var(--linha)"/><text x="${m.l - 6}" y="${y(v, fpsMax) + 4}" text-anchor="end" font-size="11" fill="var(--suave)">${v}</text>`).join("") +
        [0, 50, 100].map((v) => `<text x="${W - m.r + 6}" y="${y(v, 100) + 4}" font-size="11" fill="#9aa7c4">${v}%</text>`).join("") +
        `<path d="${linha((a) => a.cpu, 100)}" fill="none" stroke="#9aa7c4" stroke-width="1.5"/>` +
        `<path d="${linha((a) => a.fps_1_low, fpsMax)}" fill="none" stroke="var(--ciano)" stroke-width="2"/>` +
        `<path d="${linha((a) => a.fps, fpsMax)}" fill="none" stroke="var(--azul)" stroke-width="2.5"/>` +
        (curto ? "" : [0, 0.5, 1].map((k) => `<text x="${x(tMax * k)}" y="${H - 6}" text-anchor="middle" font-size="11" fill="var(--suave)">${Math.round(tMax * k / 60)} min</text>`).join(""));
    };
    const ro = new ResizeObserver(desenhar);
    ro.observe(box);
  }

  $("#verLog").addEventListener("click", async () => {
    const linhas = await chamar("ler_log");
    abrirDialogo("Log do Otimiza Legal", [
      el("pre", { class: "log" }, linhas.length ? linhas.join("\n") : "Log vazio."),
      el("button", { class: "btn", onclick: async () => {
        try { await navigator.clipboard.writeText(linhas.join("\n")); toast("Log copiado."); } catch { toast("Não foi possível copiar."); }
      } }, "Copiar log")]);
  });
  $("#abrirLogs").addEventListener("click", () => chamar("abrir_pasta_logs"));
  $("#copiarRel").addEventListener("click", async () => {
    if (!textoRelatorio) return toast("Abra uma partida (Ver) ou faça uma comparação primeiro.");
    try { await navigator.clipboard.writeText(textoRelatorio); toast("Relatório copiado. Cole onde quiser."); } catch { toast("Não foi possível copiar."); }
  });

  // ---------- Ações ----------
  async function salvar(mudar) {
    const c = structuredClone(E.cfg);
    mudar(c);
    render(await chamar("salvar_config", { cfg: c }));
  }

  async function usarPreset(id) {
    render(await chamar("aplicar_preset", { id }));
  }

  $("#go").addEventListener("click", async () => {
    if (ocupado) return;
    ocupado = true;
    $("#go").disabled = true;
    $("#go").textContent = E.ativo ? "Desfazendo…" : "Aplicando…";
    try {
      const novo = await chamar(E.ativo ? "sair_do_modo_jogo" : "entrar_em_campo");
      toast(novo.ativo ? "Modo jogo ligado. Bom jogo!" : "Tudo voltou ao normal. A partida foi gravada em Relatórios.");
      ocupado = false;
      render(novo);
    } catch {
      ocupado = false;
      render(E);
    }
  });

  $("#medirRef").addEventListener("click", async () => {
    render(await chamar("medir_referencia"));
    toast("Medindo sem otimizar. Jogue uns 5 minutos e clique em Parar medição.");
  });

  $("#auto").addEventListener("change", (e) => salvar((c) => (c.automatico = e.target.checked)));
  $("#desligarTudo").addEventListener("click", () => salvar((c) => { for (const k in c.otimizacoes) c.otimizacoes[k] = false; c.perfil = "personalizado"; }));
  $("#limparHist").addEventListener("click", async () => render(await chamar("limpar_historico")));

  function abrirDialogo(titulo, filhos) {
    $("#dlgTitulo").textContent = titulo;
    $("#dlgCorpo").replaceChildren(...filhos);
    const d = $("#dlg");
    if (!d.open) d.showModal();
  }
  $("#dlgFechar").addEventListener("click", () => $("#dlg").close());

  async function mostrarPrevia() {
    const itens = await chamar("previa");
    abrirDialogo("O que vai mudar", itens.length
      ? itens.map((p) => el("div", { class: "prev" }, el("b", {}, p.nome),
          p.linhas.length ? el("ul", {}, ...p.linhas.map((l) => el("li", {}, l))) : null,
          p.aviso ? el("span", { class: "aviso" }, p.aviso) : null))
      : [el("p", { class: "vazio" }, "Nenhuma otimização ligada.")]);
  }
  $("#verPrevia").addEventListener("click", mostrarPrevia);
  $("#verPrevia2").addEventListener("click", mostrarPrevia);

  // Escolher entre os programas abertos (para jogos e listas).
  document.querySelectorAll("[data-abrir-procs]").forEach((b) => b.addEventListener("click", async () => {
    const alvo = b.dataset.abrirProcs;
    const procs = await chamar("processos");
    abrirDialogo(alvo === "jogo" ? "Qual destes é o jogo?" : "Escolha o programa", procs.map((p) =>
      el("div", { class: "proc" }, el("span", {}, el("b", {}, p.nome), " ", el("small", {}, `${fmt(p.cpu_pct, 1)}% CPU · ${fmt(p.ram_mb)} MB`)),
        el("button", { class: "btn", onclick: async () => {
          if (alvo === "jogo") await salvar((c) => c.jogos.push({ nome: p.nome.replace(/\.exe$/i, ""), exe: p.nome, perfil: "" }));
          else await salvar((c) => { if (!c[alvo].some((x) => x.toLowerCase() === p.nome.toLowerCase())) c[alvo].push(p.nome); });
          $("#dlg").close();
          toast(`${p.nome} adicionado.`);
        } }, "Adicionar"))));
  }));

  $("#addJogo").addEventListener("submit", (e) => {
    e.preventDefault();
    const nome = $("#jogoNovoNome").value.trim(), exe = $("#jogoNovoExe").value.trim();
    if (!nome || !exe) return;
    salvar((c) => c.jogos.push({ nome, exe, perfil: "" }));
    e.target.reset();
  });
  document.querySelectorAll("form[data-lista]").forEach((f) => f.addEventListener("submit", (e) => {
    e.preventDefault();
    const v = f.querySelector("input").value.trim();
    const chave = f.dataset.lista;
    if (v) salvar((c) => { if (!c[chave].some((x) => x.toLowerCase() === v.toLowerCase())) c[chave].push(v); });
    f.reset();
  }));

  async function reabrirAdmin() {
    await chamar("reabrir_como_admin");
  }

  // ---------- Início ----------
  listen("estado", (ev) => { if (!ocupado) render(ev.payload); });
  listen("eventos", (ev) => {
    const corrigidos = ev.payload.filter((e) => e.nivel !== "info");
    if (corrigidos.length) toast(corrigidos[0].mensagem);
  });
  chamar("estado").then(render);
})();
