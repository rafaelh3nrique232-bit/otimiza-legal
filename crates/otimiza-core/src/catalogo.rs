//! Catálogo fixo: as otimizações, as regras do vigia e os perfis prontos.
//! Tudo aqui é só descrição — quem age é o `motor` e o `vigia`.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct InfoOtimizacao {
    pub id: &'static str,
    pub nome: &'static str,
    /// O que muda, em uma frase.
    pub descricao: &'static str,
    /// Como volta ao normal.
    pub reversao: &'static str,
    pub avancado: bool,
    pub precisa_admin: bool,
    /// `false` = ainda não implementada nesta versão (aparece desativada na interface).
    pub disponivel: bool,
    pub observacao: &'static str,
}

pub const OTIMIZACOES: &[InfoOtimizacao] = &[
    InfoOtimizacao {
        id: "plano_energia",
        nome: "Plano de energia",
        descricao: "Troca para o plano Alto desempenho enquanto você joga.",
        reversao: "Volta para o plano que estava ativo antes.",
        avancado: false,
        precisa_admin: false,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "prioridade_jogo",
        nome: "Prioridade do jogo",
        descricao: "Registra prioridade Alta para o .exe do jogo pela opção nativa do Windows, sem abrir o processo do jogo.",
        reversao: "Apaga o registro e o jogo volta à prioridade normal.",
        avancado: false,
        precisa_admin: true,
        disponivel: true,
        observacao: "Vale a partir da próxima vez que o jogo abrir.",
    },
    InfoOtimizacao {
        id: "apps_segundo_plano",
        nome: "Apps em segundo plano",
        descricao: "Baixa a prioridade dos apps da sua lista (navegadores, sincronizadores). Não fecha nada.",
        reversao: "Devolve a prioridade original de cada app.",
        avancado: false,
        precisa_admin: false,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "pausar_atualizacoes",
        nome: "Windows Update e entrega",
        descricao: "Pausa os serviços do Windows Update, do orquestrador e da otimização de entrega.",
        reversao: "Liga de novo os serviços que estavam rodando.",
        avancado: false,
        precisa_admin: true,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "pausar_indexacao",
        nome: "Indexação do Windows",
        descricao: "Pausa o serviço de indexação de arquivos (Windows Search), que lê o disco em segundo plano e disputa com o jogo na hora de carregar texturas.",
        reversao: "Liga o serviço de novo ao sair do modo jogo.",
        avancado: false,
        precisa_admin: true,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "memoria_espera",
        nome: "Memória em espera",
        descricao: "Esvazia a lista de memória em espera uma vez, só se a RAM livre estiver abaixo do limite.",
        reversao: "Não precisa: o Windows reconstrói o cache sozinho.",
        avancado: false,
        precisa_admin: true,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "resolucao_timer",
        nome: "Resolução do timer",
        descricao: "Pede timer de 1 ms ao sistema.",
        reversao: "Libera o pedido.",
        avancado: false,
        precisa_admin: false,
        disponivel: false,
        observacao: "Em estudo: no Windows 11 o ajuste só vale para o próprio app, então ainda não ajuda o jogo.",
    },
    InfoOtimizacao {
        id: "notificacoes",
        nome: "Notificações",
        descricao: "Silencia as notificações (toasts) do Windows durante a partida.",
        reversao: "Restaura a configuração anterior.",
        avancado: false,
        precisa_admin: false,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "gpu_dedicada",
        nome: "GPU dedicada",
        descricao: "Marca o jogo para usar a placa de vídeo de alto desempenho (notebooks com duas GPUs).",
        reversao: "Remove a marcação.",
        avancado: false,
        precisa_admin: false,
        disponivel: true,
        observacao: "Vale a partir da próxima vez que o jogo abrir.",
    },
    InfoOtimizacao {
        id: "modo_jogo_dvr",
        nome: "Modo de Jogo e gravação",
        descricao: "Liga o Modo de Jogo do Windows e desliga a gravação em segundo plano do Xbox Game Bar.",
        reversao: "Restaura os valores anteriores.",
        avancado: true,
        precisa_admin: false,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "plano_maximo",
        nome: "Plano Desempenho Máximo",
        descricao: "Cria um plano Desempenho Máximo só para a partida: processador sem economia de energia e sem estacionar núcleos. Substitui o Alto desempenho.",
        reversao: "Volta ao plano anterior e apaga o plano temporário.",
        avancado: true,
        precisa_admin: false,
        disponivel: true,
        observacao: "Esquenta mais o PC e, em notebook, gasta mais bateria. Se o Windows bloquear, usa o Alto desempenho.",
    },
    InfoOtimizacao {
        id: "servicos_extras",
        nome: "Serviços em segundo plano",
        descricao: "Pausa SysMain (pré-carregamento), DiagTrack (telemetria), BITS (transferências) e MapsBroker (mapas) durante a partida.",
        reversao: "Liga de novo os serviços que estavam rodando.",
        avancado: true,
        precisa_admin: true,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "congelar_apps",
        nome: "Congelar apps escolhidos",
        descricao: "Congela por completo os apps da sua lista \"Congelar durante o jogo\": eles param de usar CPU até a partida acabar.",
        reversao: "Descongela todos ao sair do modo jogo, do jeito que estavam.",
        avancado: true,
        precisa_admin: false,
        disponivel: true,
        observacao: "Use só com apps que você não vai usar durante o jogo (ex.: navegador). A lista começa vazia.",
    },
    InfoOtimizacao {
        id: "janela_flip",
        nome: "Otimização para jogos em janela",
        descricao: "Liga a otimização do Windows 11 que faz jogos DirectX 10/11 em janela ou sem borda funcionarem como tela cheia (menos latência).",
        reversao: "Restaura a configuração anterior.",
        avancado: true,
        precisa_admin: false,
        disponivel: true,
        observacao: "Vale a partir da próxima vez que o jogo abrir. No Windows 10 não tem efeito.",
    },
    InfoOtimizacao {
        id: "transparencia",
        nome: "Transparência do Windows",
        descricao: "Desliga os efeitos de transparência da barra de tarefas e das janelas durante o jogo. Ajuda em placas de vídeo fracas.",
        reversao: "Liga de novo ao sair do modo jogo.",
        avancado: true,
        precisa_admin: false,
        disponivel: true,
        observacao: "",
    },
    InfoOtimizacao {
        id: "rede_nagle",
        nome: "Rede (Nagle)",
        descricao: "Desliga o algoritmo de Nagle nas placas de rede ativas. Ganho pequeno, só em alguns jogos online.",
        reversao: "Restaura os valores anteriores.",
        avancado: true,
        precisa_admin: true,
        disponivel: true,
        observacao: "Pode exigir reconectar a rede para valer.",
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct InfoRegra {
    pub id: &'static str,
    pub nome: &'static str,
    pub como_percebe: &'static str,
    pub correcao: &'static str,
    /// Modo padrão: "corrigir" ou "avisar".
    pub padrao: &'static str,
    pub pode_corrigir: bool,
    pub disponivel: bool,
}

pub const REGRAS: &[InfoRegra] = &[
    InfoRegra {
        id: "app_pesado",
        nome: "App pesando em segundo plano",
        como_percebe: "Um processo fora do jogo passa do limite de CPU por vários segundos seguidos.",
        correcao: "Baixa a prioridade dele até o fim da partida.",
        padrao: "corrigir",
        pode_corrigir: true,
        disponivel: true,
    },
    InfoRegra {
        id: "ram_cheia",
        nome: "RAM quase cheia",
        como_percebe: "Memória em uso acima do limite.",
        correcao: "Esvazia a memória em espera (precisa de administrador) e mostra quem ocupa mais.",
        padrao: "corrigir",
        pode_corrigir: true,
        disponivel: true,
    },
    InfoRegra {
        id: "disco_disputado",
        nome: "Disco disputado",
        como_percebe: "Outro programa lê ou grava muito no disco por vários segundos, atrasando o carregamento de texturas do jogo.",
        correcao: "Baixa a prioridade dele e mostra quem é. Se for protegido (como o antivírus), só avisa.",
        padrao: "corrigir",
        pode_corrigir: true,
        disponivel: true,
    },
    InfoRegra {
        id: "plano_alterado",
        nome: "Ajuste desfeito por outro programa",
        como_percebe: "O plano de energia saiu do Alto desempenho no meio da partida.",
        correcao: "Reaplica o plano.",
        padrao: "corrigir",
        pode_corrigir: true,
        disponivel: true,
    },
    InfoRegra {
        id: "bateria",
        nome: "Notebook na bateria",
        como_percebe: "O carregador foi desconectado durante o jogo.",
        correcao: "Só avisa: o desempenho cai na bateria.",
        padrao: "avisar",
        pode_corrigir: false,
        disponivel: true,
    },
    InfoRegra {
        id: "temperatura",
        nome: "Superaquecimento",
        como_percebe: "Algum sensor passa do limite de temperatura (quando o Windows expõe os sensores).",
        correcao: "Só avisa: sugere limitar o FPS e checar a ventilação.",
        padrao: "avisar",
        pode_corrigir: false,
        disponivel: true,
    },
    InfoRegra {
        id: "stutter",
        nome: "Travadinhas (stutter)",
        como_percebe: "Picos no tempo de frame (leitura via ETW).",
        correcao: "Pausa o que estiver usando o disco.",
        padrao: "corrigir",
        pode_corrigir: true,
        disponivel: false,
    },
    InfoRegra {
        id: "ping",
        nome: "Ping alto ou perda de pacotes",
        como_percebe: "Latência acima do seu normal.",
        correcao: "Pausa downloads em segundo plano.",
        padrao: "corrigir",
        pode_corrigir: true,
        disponivel: false,
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub nome: &'static str,
    pub descricao: &'static str,
    pub otimizacoes: &'static [&'static str],
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "leve",
        nome: "Leve",
        descricao: "Só o essencial, quase sem mexer no sistema.",
        otimizacoes: &["plano_energia", "pausar_atualizacoes", "notificacoes"],
    },
    Preset {
        id: "equilibrado",
        nome: "Equilibrado",
        descricao: "O padrão: tudo que é seguro e reversível.",
        otimizacoes: &[
            "plano_energia",
            "prioridade_jogo",
            "apps_segundo_plano",
            "pausar_atualizacoes",
            "pausar_indexacao",
            "memoria_espera",
            "notificacoes",
            "gpu_dedicada",
        ],
    },
    Preset {
        id: "competitivo",
        nome: "Competitivo",
        descricao: "Tudo ligado, inclusive os avançados.",
        otimizacoes: &[
            "plano_energia",
            "prioridade_jogo",
            "apps_segundo_plano",
            "pausar_atualizacoes",
            "pausar_indexacao",
            "memoria_espera",
            "notificacoes",
            "gpu_dedicada",
            "modo_jogo_dvr",
            "rede_nagle",
        ],
    },
    Preset {
        id: "turbo",
        nome: "Turbo",
        descricao: "O máximo de desempenho: tudo do Competitivo, plano Desempenho Máximo, serviços extras pausados, apps da sua lista congelados e efeitos visuais desligados. Esquenta mais o PC.",
        otimizacoes: &[
            "plano_maximo",
            "prioridade_jogo",
            "apps_segundo_plano",
            "congelar_apps",
            "pausar_atualizacoes",
            "pausar_indexacao",
            "servicos_extras",
            "memoria_espera",
            "notificacoes",
            "gpu_dedicada",
            "modo_jogo_dvr",
            "janela_flip",
            "transparencia",
            "rede_nagle",
        ],
    },
    Preset {
        id: "notebook",
        nome: "Notebook",
        descricao: "Poupa bateria e calor, sem plano de energia no máximo.",
        otimizacoes: &[
            "prioridade_jogo",
            "apps_segundo_plano",
            "pausar_atualizacoes",
            "pausar_indexacao",
            "notificacoes",
            "gpu_dedicada",
        ],
    },
];

pub fn otimizacao(id: &str) -> Option<&'static InfoOtimizacao> {
    OTIMIZACOES.iter().find(|o| o.id == id)
}

pub fn regra(id: &str) -> Option<&'static InfoRegra> {
    REGRAS.iter().find(|r| r.id == id)
}

pub fn preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn presets_so_usam_otimizacoes_disponiveis() {
        for p in PRESETS {
            for id in p.otimizacoes {
                let o = otimizacao(id).unwrap_or_else(|| panic!("{id} não existe"));
                assert!(o.disponivel, "{} usa {id}, que não está disponível", p.id);
            }
        }
    }

    #[test]
    fn ids_unicos() {
        let mut ids: Vec<_> = OTIMIZACOES.iter().map(|o| o.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), OTIMIZACOES.len());
    }
}
