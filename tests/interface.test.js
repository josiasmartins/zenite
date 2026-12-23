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
  assert.match(l.situacao(peca({ problema: 10 }), []).texto, /código 10/);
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
