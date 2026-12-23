"use strict";
const test = require("node:test");
const assert = require("node:assert");
const l = require("../src/web/assets/logica.js");

const peca = (extra) => ({
  nome: "Câmera HD",
  fabricante: "Fab",
  categoria: "Câmera",
  problema: 0,
  hardwareIds: ["USB\\CAM"],
  ...extra,
});
const lista = [peca(), peca({ nome: "Realtek", categoria: "Som" })];

test("conta as peças por categoria, em ordem", () => {
  assert.deepStrictEqual(l.contarCategorias(lista), [["Câmera", 1], ["Som", 1]]);
});

test("filtra por categoria e por busca sem acento", () => {
  assert.strictEqual(l.filtrar(lista, "", "").length, 2);
  assert.strictEqual(l.filtrar(lista, "Som", "").length, 1);
  assert.strictEqual(l.filtrar(lista, "", "  camera ")[0].nome, "Câmera HD");
  assert.strictEqual(l.filtrar(lista, "Som", "camera").length, 0);
});

test("mostra a situação de cada peça", () => {
  const atualizacao = [{ hardwareId: "usb\\cam" }];
  assert.strictEqual(l.situacao(peca(), []), null);
  assert.strictEqual(l.situacao(peca(), atualizacao).texto, "Atualização disponível");
  assert.strictEqual(l.situacao(peca({ problema: 28 }), []).texto, "Sem driver");
  assert.strictEqual(l.situacao(peca({ problema: 22 }), []).texto, "Desativado");
  assert.strictEqual(l.situacao(peca({ problema: 10 }), []).texto, "Com problema");
});

test("firmware pede uma confirmação mais forte", () => {
  assert.strictEqual(l.palavraDeConfirmacao([{ firmware: false }]), "SIM");
  assert.strictEqual(l.palavraDeConfirmacao([{ firmware: false }, { firmware: true }]), "FIRMWARE");
});

test("só o que falhou continua pendente", () => {
  const atualizacoes = [{ titulo: "Som" }, { titulo: "Rede" }];
  const itens = [{ titulo: "Som", ok: true }, { titulo: "Rede", ok: false }];
  assert.deepStrictEqual(l.pendentes(atualizacoes, itens), [{ titulo: "Rede" }]);
});

test("explica categorias e problemas em linguagem simples", () => {
  assert.match(l.descricaoCategoria("Som"), /microfone/);
  assert.match(l.descricaoCategoria(""), /Todas as peças/);
  assert.match(l.explicacaoProblema(28), /driver/);
  assert.match(l.explicacaoProblema(99), /código 99/);
});

test("mostra um nome de computador legível", () => {
  assert.strictEqual(l.nomeDoComputador("ASUSTeK COMPUTER INC.", "ASUS TUF F15 FX507VU_FX507VU"), "ASUS TUF F15 FX507VU");
  assert.strictEqual(l.nomeDoComputador("Dell Inc.", "XPS 15"), "Dell XPS 15");
  assert.strictEqual(l.nomeDoComputador("Gigabyte", "System Product Name"), "Seu computador");
});

test("soma atualizações das duas fontes e problemas", () => {
  const t = l.totais(
    [peca(), peca({ problema: 28 })],
    [{ hardwareId: "x" }],
    [{ situacao: "desatualizado" }, { situacao: "emDia" }],
  );
  assert.deepStrictEqual(t, { atualizacoes: 2, problemas: 1, pecas: 2 });
});

test("liga a atualização às peças e escolhe o selo do fabricante", () => {
  assert.strictEqual(l.pecasDaAtualizacao({ hardwareId: "usb\\cam" }, lista).length, 2);
  assert.strictEqual(l.seloFabricante("emDia").texto, "Em dia");
  assert.strictEqual(l.seloFabricante("outro").texto, "Confira no site");
});

test("o que precisa de ação vem primeiro", () => {
  const ordem = l.porUrgencia(["emDia", "naoVerificado", "desatualizado"].map((situacao) => ({ situacao })));
  assert.deepStrictEqual(ordem.map((f) => f.situacao), ["desatualizado", "naoVerificado", "emDia"]);
});

test("descreve a ação e o andamento do download", () => {
  assert.strictEqual(l.textoDaAcao("instalar"), "Baixar e instalar");
  assert.match(l.textoDaAcao("assistente"), /Intel/);
  const f = { acao: "instalar", componente: "GPU", instalado: "1", disponivel: "2", tipo: "BIOS" };
  assert.match(l.resumoDaOferta(f)[0], /1 → 2/);
  assert.match(l.resumoDaOferta({ acao: "assistente" })[1], /termos/);
  assert.strictEqual(l.textoDoProgresso({ fase: "Baixando", baixado: 524288000, total: 1048576000 }), "Baixando: 50% (500 de 1000 MB)");
  assert.strictEqual(l.textoDoProgresso({ fase: "Instalando", baixado: 0, total: 0 }), "Instalando…");
});
