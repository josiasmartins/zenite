"use strict";
// Regras e textos da interface sem acesso à tela, para poderem ser testados com Node.

const DESCRICOES = {
  "Vídeo": "Desenha as imagens da tela. O driver afeta jogos, vídeos e estabilidade.",
  "Monitor": "Telas ligadas ao computador.",
  "Som": "Alto-falantes, microfone e fones.",
  "Câmera": "Webcam usada em chamadas e fotos.",
  "Bluetooth": "Conexão sem fio com fones, mouse, controles e celular.",
  "Rede": "Wi-Fi e cabo: é o que coloca o computador na internet.",
  "Teclado, mouse e toque": "Teclado, mouse, touchpad e controles.",
  "Armazenamento": "SSDs, HDs e as controladoras que leem seus arquivos.",
  "USB": "Portas e controladoras USB.",
  "Processador": "O cérebro do computador. Cada núcleo aparece separado.",
  "Placa-mãe e chipset": "Componentes que fazem as peças conversarem entre si.",
  "Firmware": "Programas gravados nas peças, como a BIOS.",
  "Bateria": "Bateria e carregador.",
  "Biometria": "Leitor de digital e reconhecimento facial.",
  "Impressora": "Impressoras e multifuncionais.",
  "Outros": "Itens que não se encaixam nas demais categorias.",
};

const PROBLEMAS = {
  10: "O dispositivo não conseguiu iniciar. Reinicie o computador ou reinstale o driver.",
  22: "Está desativado no Gerenciador de Dispositivos.",
  28: "Falta instalar o driver desta peça.",
  43: "O Windows parou o dispositivo porque ele informou falhas.",
};

const descricaoCategoria = (categoria) =>
  DESCRICOES[categoria] || "Todas as peças encontradas no seu computador.";

const explicacaoProblema = (codigo) =>
  PROBLEMAS[codigo] || `O Windows informou um problema (código ${codigo}).`;

const normalizar = (t) =>
  t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

function nomeDoComputador(fabricante, modelo) {
  const limpo = modelo.replace(/_.*$/, "").trim();
  if (!limpo || /system product name|to be filled|default string/i.test(limpo)) {
    return "Seu computador";
  }
  const marca = fabricante.split(" ")[0];
  return normalizar(limpo).includes(normalizar(marca).slice(0, 4)) ? limpo : `${marca} ${limpo}`;
}

function contarCategorias(dispositivos) {
  const contagem = new Map();
  for (const d of dispositivos) {
    contagem.set(d.categoria, (contagem.get(d.categoria) || 0) + 1);
  }
  return [...contagem].sort(([a], [b]) => a.localeCompare(b, "pt-BR"));
}

function filtrar(dispositivos, categoria, busca) {
  const termo = normalizar(busca.trim());
  return dispositivos.filter(
    (d) =>
      (!categoria || d.categoria === categoria) &&
      normalizar(`${d.nome} ${d.fabricante} ${d.categoria}`).includes(termo),
  );
}

function pecasDaAtualizacao(atualizacao, dispositivos) {
  const alvo = atualizacao.hardwareId.toLowerCase();
  return dispositivos.filter((d) => d.hardwareIds.some((h) => h.toLowerCase() === alvo));
}

const temAtualizacao = (dispositivo, atualizacoes) =>
  atualizacoes.some((a) => pecasDaAtualizacao(a, [dispositivo]).length > 0);

function situacao(dispositivo, atualizacoes) {
  if (dispositivo.problema === 28) return { texto: "Sem driver", tipo: "risco" };
  if (dispositivo.problema === 22) return { texto: "Desativado", tipo: "risco" };
  if (dispositivo.problema !== 0) return { texto: "Com problema", tipo: "risco" };
  if (temAtualizacao(dispositivo, atualizacoes)) {
    return { texto: "Atualização disponível", tipo: "novo" };
  }
  return null;
}

const SELOS = {
  desatualizado: { texto: "Atualização disponível", tipo: "novo" },
  emDia: { texto: "Em dia", tipo: "ok" },
  naoVerificado: { texto: "Confira no site", tipo: "" },
};
const seloFabricante = (codigo) => SELOS[codigo] || SELOS.naoVerificado;

// O que precisa de ação aparece primeiro; o que está em dia, por último.
const ORDEM = ["desatualizado", "naoVerificado", "emDia"];
const porUrgencia = (fabricantes) =>
  [...fabricantes].sort((a, b) => ORDEM.indexOf(a.situacao) - ORDEM.indexOf(b.situacao));

const textoDaAcao = (acao) =>
  acao === "assistente" ? "Instalar assistente da Intel" : "Baixar e instalar";

const resumoDaOferta = (f) =>
  f.acao === "assistente"
    ? [
        "Instalar o Intel Driver & Support Assistant pelo winget",
        "Inclui aceitar os termos de licença da Intel e da loja do winget",
      ]
    : [
        `${f.componente}: versão ${f.instalado} → ${f.disponivel}`,
        "Baixar do site do fabricante e conferir a assinatura digital antes de abrir",
        f.tipo === "BIOS"
          ? "O computador vai reiniciar se o instalador da ASUS pedir"
          : "A tela pode piscar durante a instalação",
      ];

function textoDoProgresso({ fase, baixado, total }) {
  if (!total) return `${fase}…`;
  const mb = (n) => Math.round(n / 1048576);
  const porcento = Math.min(100, Math.floor((baixado * 100) / total));
  return `${fase}: ${porcento}% (${mb(baixado)} de ${mb(total)} MB)`;
}

// Executa o plano na ordem recebida. Uma falha não impede os outros drivers,
// mas cancela o firmware. `chamar` fala com o servidor e `avisar` atualiza a tela.
async function executarPlano(etapas, palavras, chamar, avisar) {
  let falhas = 0;
  for (const [i, etapa] of etapas.entries()) {
    const palavra = etapa.firmware ? palavras.firmware : palavras.drivers;
    if (!palavra) {
      avisar(i, "pulado", "Você não confirmou esta etapa.");
      continue;
    }
    if (etapa.firmware && falhas) {
      avisar(i, "pulado", "Pulado porque houve uma falha antes.");
      continue;
    }
    avisar(i, "andando", "Instalando…");
    try {
      if (etapa.alvo === "windows") {
        const r = await chamar("instalar", `ids=${etapa.ids.join(",")}&confirmacao=${palavra}`);
        const ruins = r.itens.filter((item) => !item.ok).map((item) => item.titulo);
        if (ruins.length) throw new Error(`Falhou: ${ruins.join(", ")}`);
        avisar(i, "feito", "Instalado.");
      } else {
        const r = await chamar("fabricante", `id=${etapa.id}&confirmacao=${palavra}`);
        avisar(i, "feito", r.mensagem);
      }
    } catch (e) {
      falhas += 1;
      avisar(i, "falhou", e.message);
    }
  }
  return falhas;
}

const totais = (dispositivos, atualizacoes, fabricantes) => ({
  atualizacoes:
    atualizacoes.length + fabricantes.filter((f) => f.situacao === "desatualizado").length,
  problemas: dispositivos.filter((d) => d.problema !== 0).length,
  pecas: dispositivos.length,
});

// O que continua pendente depois de uma instalação.
const pendentes = (atualizacoes, itens) =>
  atualizacoes.filter((a) => !itens.some((i) => i.ok && i.titulo === a.titulo));

const palavraDeConfirmacao = (escolhidas) =>
  escolhidas.some((a) => a.firmware) ? "FIRMWARE" : "SIM";

if (typeof module !== "undefined") {
  module.exports = {
    descricaoCategoria,
    explicacaoProblema,
    nomeDoComputador,
    contarCategorias,
    filtrar,
    pecasDaAtualizacao,
    temAtualizacao,
    situacao,
    seloFabricante,
    porUrgencia,
    executarPlano,
    textoDaAcao,
    resumoDaOferta,
    textoDoProgresso,
    totais,
    pendentes,
    palavraDeConfirmacao,
  };
}
