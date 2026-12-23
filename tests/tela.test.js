"use strict";
// Roda o app.js de verdade em uma página simulada, com um servidor falso.
const test = require("node:test");
const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const ler = (arquivo) =>
  fs.readFileSync(path.join(__dirname, "..", "src", "web", "assets", arquivo), "utf8");
const IDS = [...ler("index.html").matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]);

class Elemento {
  constructor(tag) {
    Object.assign(this, {
      tag, filhos: [], pai: null, texto: "", className: "", value: "",
      disabled: false, hidden: false, checked: false, returnValue: "",
    });
  }
  get children() {
    return this.filhos;
  }
  get textContent() {
    return this.texto + this.filhos.map((f) => f.textContent ?? String(f)).join("");
  }
  set textContent(valor) {
    this.texto = String(valor);
    this.filhos = [];
  }
  append(...itens) {
    for (const item of itens) {
      const filho = typeof item === "string" ? Object.assign(new Elemento("#texto"), { texto: item }) : item;
      filho.pai = this;
      this.filhos.push(filho);
    }
  }
  replaceChildren(...itens) {
    this.filhos = [];
    this.texto = "";
    this.append(...itens);
  }
  remove() {
    if (this.pai) this.pai.filhos = this.pai.filhos.filter((f) => f !== this);
    this.pai = null;
  }
  setAttribute() {}
  removeAttribute(nome) {
    delete this[nome];
  }
  todos() {
    return [this, ...this.filhos.flatMap((f) => f.todos())];
  }
  querySelector(seletor) {
    return this.todos().find((e) => e.className.split(" ").includes(seletor.slice(1))) || null;
  }
}

const RESPOSTAS = {
  hardware: {
    fabricante: "ASUSTeK", modelo: "Notebook", placaMae: "ASUS X", bios: "1", biosData: "2026-01-01",
    suporte: null, administrador: true,
    ficha: [{ rotulo: "Memória", valor: "16 GB" }],
    dispositivos: [
      { nome: "Webcam", categoria: "Câmera", fabricante: "F", versao: "1", data: "", problema: 0, hardwareIds: ["USB\\CAM"] },
      { nome: "Alto-falante", categoria: "Som", fabricante: "F", versao: "1", data: "", problema: 28, hardwareIds: ["HD\\SOM"] },
    ],
  },
  atualizacoes: [
    { id: "a", titulo: "Driver de som", classe: "MEDIA", hardwareId: "HD\\SOM", data: "", firmware: false },
    { id: "f", titulo: "Firmware X", classe: "Firmware", hardwareId: "X", data: "", firmware: true },
  ],
  fabricantes: [
    { id: 0, acao: "instalar", componente: "GPU", tipo: "Placa de vídeo", instalado: "1.0", disponivel: "2.0", data: "", situacao: "desatualizado", url: null, explicacao: "Novo." },
  ],
  plano: {
    etapas: [
      { alvo: "windows", ids: ["a"], id: 0, nome: "Drivers do Windows Update", itens: ["Driver de som"], firmware: false },
      { alvo: "fabricante", ids: [], id: 0, nome: "GPU", itens: ["GPU: 1.0 → 2.0"], firmware: false },
      { alvo: "windows", ids: ["f"], id: 0, nome: "Firmware do Windows Update", itens: ["Firmware X"], firmware: true },
    ],
    pendentes: ["Vídeo AMD: sem instalação automática."],
  },
  instalar: { itens: [{ titulo: "Driver de som", ok: true }], reiniciar: true },
  fabricante: { mensagem: "Instalador concluído.", reiniciar: true },
  progresso: { fase: "", baixado: 0, total: 0 },
  versao: { atual: "0.7.0", nova: null },
  "atualizar-zenite": {},
  sair: {},
};

// `respostas` troca o que o servidor falso devolve; um Error vira resposta de erro.
// `digitar` recebe a palavra pedida e devolve o que o usuário escreve (null cancela).
async function abrir({ respostas = {}, digitar = (palavra) => palavra } = {}) {
  const tela = new Map(IDS.map((id) => [id, new Elemento("div")]));
  const $ = (id) => {
    assert.ok(tela.has(id), `o index.html não tem o id "${id}"`);
    return tela.get(id);
  };
  const pedidos = [];
  const confirmacoes = [];
  const body = new Elemento("body");
  const relogios = [];

  $("confirmacao").showModal = () => {
    const palavra = $("palavra").textContent;
    confirmacoes.push({ palavra, linhas: $("resumo-instalacao").children.map((li) => li.textContent) });
    setImmediate(() => {
      const escrito = digitar(palavra);
      if (escrito !== null) {
        $("resposta").value = escrito;
        $("resposta").oninput();
      }
      const aceito = escrito !== null && !$("confirmar").disabled;
      $("confirmacao").returnValue = aceito ? "confirmar" : "cancelar";
      $("confirmacao").onclose();
    });
  };

  const contexto = {
    location: { hash: "#segredo" },
    window: { close() {} },
    document: {
      body,
      getElementById: $,
      createElement: (tag) => new Elemento(tag),
      querySelectorAll: (s) =>
        [...tela.values()].flatMap((e) => e.todos()).filter((e) => e.className.split(" ").includes(s.slice(1))),
    },
    setInterval: (tarefa) => relogios.push(tarefa),
    clearInterval() {},
    fetch: async (url, opcoes) => {
      const nome = url.replace("/api/", "");
      pedidos.push({ nome, corpo: opcoes.body, token: opcoes.headers["X-Token"] });
      const r = await (nome in respostas ? respostas[nome] : RESPOSTAS[nome]);
      const falhou = r instanceof Error;
      return { ok: !falhou, json: async () => (falhou ? { erro: r.message } : structuredClone(r)) };
    },
  };
  vm.createContext(contexto);
  vm.runInContext(ler("logica.js"), contexto);
  vm.runInContext(ler("app.js"), contexto);
  await assentar();
  return { $, pedidos, confirmacoes, body, relogios };
}

async function assentar() {
  for (let i = 0; i < 20; i++) await new Promise((r) => setImmediate(r));
}

async function clicar(elemento) {
  assert.ok(!elemento.disabled, "o botão está desativado");
  elemento.onclick();
  await assentar();
}

const botao = (raiz, texto) => raiz.todos().find((e) => e.tag === "button" && e.textContent.startsWith(texto));
const instalacoes = (pedidos) =>
  pedidos.filter((p) => ["instalar", "fabricante"].includes(p.nome)).map((p) => p.corpo);
const situacoes = ($) => $("plano").children.map((li) => li.className);

test("a verificação preenche a tela e envia o token", async () => {
  const { $, pedidos } = await abrir();
  assert.strictEqual($("total-pecas").textContent, "2");
  assert.strictEqual($("total-atualizacoes").textContent, "3");
  assert.strictEqual($("total-problemas").textContent, "1");
  assert.strictEqual($("dispositivos").children.length, 2);
  assert.strictEqual($("passo-fabricantes").className, "feito");
  assert.ok(pedidos.every((p) => p.token === "segredo"));
  assert.strictEqual($("atualizar-tudo").disabled, false);
});

test("sem administrador, ou com busca incompleta, o Atualizar tudo fica desativado", async () => {
  const semAdmin = await abrir({
    respostas: { hardware: { ...RESPOSTAS.hardware, administrador: false } },
  });
  assert.strictEqual(semAdmin.$("atualizar-tudo").disabled, true);
  assert.match(semAdmin.$("tudo-estado").textContent, /administrador/);

  const semRede = await abrir({ respostas: { atualizacoes: new Error("sem rede") } });
  assert.strictEqual(semRede.$("atualizar-tudo").disabled, true);
  assert.strictEqual(semRede.$("passo-windows").className, "falhou");
  assert.strictEqual(semRede.$("aviso").textContent, "sem rede");
});

test("filtro por categoria e busca", async () => {
  const { $ } = await abrir();
  await clicar(botao($("categorias"), "Som"));
  assert.strictEqual($("dispositivos").children.length, 1);
  $("busca").value = "webcam";
  $("busca").oninput();
  assert.match($("dispositivos").textContent, /Nenhuma peça/);
});

test("Atualizar tudo instala na ordem, com confirmação separada do firmware", async () => {
  const { $, pedidos, confirmacoes } = await abrir();
  await clicar($("atualizar-tudo"));
  assert.deepStrictEqual(confirmacoes.map((c) => c.palavra), ["SIM", "FIRMWARE"]);
  assert.deepStrictEqual(confirmacoes[0].linhas, ["Driver de som", "GPU: 1.0 → 2.0"]);
  assert.deepStrictEqual(instalacoes(pedidos), [
    "ids=a&confirmacao=SIM",
    "id=0&confirmacao=SIM",
    "ids=f&confirmacao=FIRMWARE",
  ]);
  assert.deepStrictEqual(situacoes($), ["feito", "feito", "feito"]);
  assert.match($("pendentes").textContent, /AMD/);
  assert.match($("tudo-estado").textContent, /Reinicie/);
  assert.strictEqual($("atualizar-tudo").disabled, true, "só repete depois de verificar de novo");
});

test("cancelar a primeira confirmação não instala nada", async () => {
  const { $, pedidos } = await abrir({ digitar: () => null });
  await clicar($("atualizar-tudo"));
  assert.deepStrictEqual(instalacoes(pedidos), []);
});

test("sem a palavra FIRMWARE, só os drivers são instalados", async () => {
  const { $, pedidos } = await abrir({ digitar: (p) => (p === "SIM" ? p : "SIM") });
  await clicar($("atualizar-tudo"));
  assert.strictEqual(instalacoes(pedidos).length, 2);
  assert.deepStrictEqual(situacoes($), ["feito", "feito", "pulado"]);
});

test("uma falha não para os outros drivers, mas cancela o firmware", async () => {
  const { $, pedidos } = await abrir({
    respostas: { instalar: { itens: [{ titulo: "Driver de som", ok: false }], reiniciar: false } },
  });
  await clicar($("atualizar-tudo"));
  assert.strictEqual(instalacoes(pedidos).length, 2);
  assert.deepStrictEqual(situacoes($), ["falhou", "feito", "pulado"]);
  assert.match($("tudo-estado").textContent, /falhas/);
});

test("plano vazio não pede confirmação", async () => {
  const { $, confirmacoes } = await abrir({ respostas: { plano: { etapas: [], pendentes: [] } } });
  await clicar($("atualizar-tudo"));
  assert.strictEqual(confirmacoes.length, 0);
  assert.match($("tudo-estado").textContent, /Não há nada/);
});

test("instalar só as selecionadas do Windows Update", async () => {
  const { $, pedidos } = await abrir();
  await clicar($("instalar"));
  assert.deepStrictEqual(instalacoes(pedidos), ["ids=a&confirmacao=SIM"]);
  assert.match($("estado").textContent, /Reinicie/);
  assert.match($("atualizacoes").textContent, /Instalado: Driver de som/);
});

test("baixar e instalar direto do fabricante", async () => {
  const { $, pedidos } = await abrir();
  await clicar(botao($("fabricantes"), "Baixar e instalar"));
  assert.deepStrictEqual(instalacoes(pedidos), ["id=0&confirmacao=SIM"]);
  assert.match($("fabricantes").textContent, /Instalador concluído/);
  assert.strictEqual(botao($("fabricantes"), "Baixar e instalar"), undefined);
});

test("erro na instalação do fabricante aparece no aviso", async () => {
  const { $ } = await abrir({ respostas: { fabricante: new Error("Assinatura inválida") } });
  await clicar(botao($("fabricantes"), "Baixar e instalar"));
  assert.strictEqual($("aviso").textContent, "Assinatura inválida");
  assert.match($("fabricantes").textContent, /Não foi possível concluir\. Assinatura inválida/);
});

test("encerrar avisa o servidor e troca a tela", async () => {
  const { $, pedidos, body } = await abrir();
  await clicar($("sair"));
  assert.strictEqual(pedidos.at(-1).nome, "sair");
  assert.match(body.textContent, /encerrado/);
});

test("o Enter na confirmação aciona Instalar, e não Cancelar", () => {
  const formulario = ler("index.html").match(/<form method="dialog">[\s\S]*?<\/form>/)[0];
  assert.match(formulario.match(/<button[^>]*>/)[0], /id="confirmar"/);
});

test("a confirmação aceita minúsculas e espaços, e envia a palavra certa", async () => {
  const { $, pedidos } = await abrir({ digitar: (p) => ` ${p.toLowerCase()} ` });
  await clicar(botao($("fabricantes"), "Baixar e instalar"));
  assert.deepStrictEqual(instalacoes(pedidos), ["id=0&confirmacao=SIM"]);
});

test("a ficha mostra o computador, a placa-mãe, a BIOS e as peças", async () => {
  const { $ } = await abrir();
  const ficha = $("ficha").textContent;
  for (const trecho of ["Notebook", "ASUS X", "2026-01-01", "Memória", "16 GB"]) {
    assert.ok(ficha.includes(trecho), trecho);
  }
});

const COM_NOVIDADE = { versao: { atual: "0.7.0", nova: "v0.8.0" } };

test("sem versão nova, o aviso fica escondido", async () => {
  const { $ } = await abrir();
  assert.strictEqual($("novidade").hidden, true);
  assert.strictEqual($("versao").textContent, "Versão 0.7.0");
});

test("com versão nova, um clique atualiza o Zênite e encerra a tela", async () => {
  const { $, pedidos, body } = await abrir({ respostas: COM_NOVIDADE });
  assert.strictEqual($("novidade").hidden, false);
  assert.match($("novidade-texto").textContent, /v0\.8\.0/);
  await clicar($("atualizar-zenite"));
  assert.ok(pedidos.some((p) => p.nome === "atualizar-zenite"));
  assert.match(body.textContent, /Zênite atualizado/);
});

test("se a atualização do Zênite falhar, a tela continua e mostra o motivo", async () => {
  const { $, body } = await abrir({
    respostas: { ...COM_NOVIDADE, "atualizar-zenite": new Error("hash diferente") },
  });
  await clicar($("atualizar-zenite"));
  assert.strictEqual($("aviso").textContent, "hash diferente");
  assert.match($("novidade-texto").textContent, /continua igual/);
  assert.strictEqual(body.textContent, "");
});

test("durante o download a barra mostra o andamento", async () => {
  let terminar;
  const { $, relogios } = await abrir({
    respostas: {
      fabricante: new Promise((r) => (terminar = r)),
      progresso: { fase: "Baixando", baixado: 524288000, total: 1048576000 },
    },
  });
  await clicar(botao($("fabricantes"), "Baixar e instalar"));
  await relogios.at(-1)();
  const barra = $("fabricantes").todos().find((e) => e.tag === "progress");
  assert.deepStrictEqual([barra.value, barra.max], [524288000, 1048576000]);
  assert.match($("fabricantes").textContent, /Baixando: 50%/);
  assert.strictEqual($("atualizar-tudo").disabled, true);
  terminar(RESPOSTAS.fabricante);
  await assentar();
  assert.strictEqual($("atualizar-tudo").disabled, false);
});

test("Verificar novamente consulta tudo outra vez", async () => {
  const { $, pedidos } = await abrir();
  const antes = pedidos.length;
  await clicar($("verificar"));
  assert.deepStrictEqual(pedidos.slice(antes).map((p) => p.nome).sort(), ["atualizacoes", "fabricantes", "hardware"]);
});

test("sem instalação automática, o cartão leva ao site oficial", async () => {
  const oferta = { ...RESPOSTAS.fabricantes[0], acao: "", situacao: "naoVerificado", url: "https://www.amd.com/en/support" };
  const { $ } = await abrir({ respostas: { fabricantes: [oferta] } });
  const link = $("fabricantes").todos().find((e) => e.tag === "a");
  assert.strictEqual(link.href, "https://www.amd.com/en/support");
});
