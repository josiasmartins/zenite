"use strict";
// Regras da interface sem acesso à tela, para poderem ser testadas com Node.

const normalizar = (t) =>
  t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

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

function temAtualizacao(dispositivo, atualizacoes) {
  const ids = dispositivo.hardwareIds.map((h) => h.toLowerCase());
  return atualizacoes.some((a) => ids.includes(a.hardwareId.toLowerCase()));
}

function situacao(dispositivo, atualizacoes) {
  if (dispositivo.problema === 28) return { texto: "Sem driver", risco: true };
  if (dispositivo.problema === 22) return { texto: "Desativado", risco: true };
  if (dispositivo.problema !== 0) {
    return { texto: `Problema (código ${dispositivo.problema})`, risco: true };
  }
  if (temAtualizacao(dispositivo, atualizacoes)) {
    return { texto: "Atualização disponível", risco: false };
  }
  return null;
}

// O que continua pendente depois de uma instalação.
const pendentes = (atualizacoes, itens) =>
  atualizacoes.filter((a) => !itens.some((i) => i.ok && i.titulo === a.titulo));

const palavraDeConfirmacao = (escolhidas) =>
  escolhidas.some((a) => a.firmware) ? "FIRMWARE" : "SIM";

if (typeof module !== "undefined") {
  module.exports = {
    contarCategorias,
    filtrar,
    temAtualizacao,
    situacao,
    pendentes,
    palavraDeConfirmacao,
  };
}
