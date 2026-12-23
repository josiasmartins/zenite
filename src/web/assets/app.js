"use strict";
/* global descricaoCategoria, explicacaoProblema, nomeDoComputador, contarCategorias, filtrar,
   pecasDaAtualizacao, situacao, seloFabricante, totais, porUrgencia, textoDaAcao, resumoDaOferta, textoDoProgresso, executarPlano, pendentes, palavraDeConfirmacao */

const token = location.hash.slice(1);
const $ = (id) => document.getElementById(id);
const estado = {
  dispositivos: [],
  atualizacoes: [],
  fabricantes: [],
  marcadas: new Set(),
  categoria: "",
  ocupado: false,
  administrador: false,
  verificado: false,
};

// Todo texto vindo do sistema ou da internet entra como texto, nunca como HTML.
function criar(tag, texto, classe) {
  const e = document.createElement(tag);
  if (texto) e.textContent = texto;
  if (classe) e.className = classe;
  return e;
}

function link(url, texto, classe) {
  const a = criar("a", texto, classe);
  a.href = url;
  a.target = "_blank";
  a.rel = "noopener noreferrer";
  return a;
}

const selo = ({ texto, tipo }) => criar("span", texto, `selo ${tipo}`);

async function api(caminho, corpo) {
  const r = await fetch(`/api/${caminho}`, {
    method: corpo === undefined ? "GET" : "POST",
    headers: { "X-Token": token },
    body: corpo,
  });
  const dados = await r.json();
  if (!r.ok) throw new Error(dados.erro);
  return dados;
}

function avisar(mensagem) {
  $("aviso").textContent = mensagem;
  $("aviso").hidden = !mensagem;
}

// Executa uma etapa da verificação e mostra o andamento dela.
async function passo(nome, tarefa) {
  const item = $(`passo-${nome}`);
  item.className = "andando";
  try {
    await tarefa();
    item.className = "feito";
  } catch (e) {
    item.className = "falhou";
    throw e;
  }
}

function ocupar(valor) {
  estado.ocupado = valor;
  $("verificar").disabled = valor;
  $("atualizar-tudo").disabled = valor || !estado.verificado || !estado.administrador;
  document.querySelectorAll(".acao").forEach((b) => (b.disabled = valor));
  atualizarBotao();
}

const escolhidas = () => estado.atualizacoes.filter((a) => estado.marcadas.has(a.id));

function atualizarBotao() {
  const n = escolhidas().length;
  $("instalar").disabled = estado.ocupado || n === 0;
  $("instalar").textContent = n ? `Instalar selecionadas (${n})` : "Instalar selecionadas";
}

function desenharTotais() {
  const t = totais(estado.dispositivos, estado.atualizacoes, estado.fabricantes);
  $("total-atualizacoes").textContent = t.atualizacoes;
  $("total-problemas").textContent = t.problemas;
  $("total-pecas").textContent = t.pecas;
}

function desenharCategorias() {
  const itens = [["", estado.dispositivos.length], ...contarCategorias(estado.dispositivos)];
  $("categorias").replaceChildren(
    ...itens.map(([nome, total]) => {
      const b = criar("button");
      b.append(criar("span", nome || "Tudo"), criar("span", String(total)));
      b.setAttribute("aria-current", String(estado.categoria === nome));
      if (nome) b.title = descricaoCategoria(nome);
      b.onclick = () => {
        estado.categoria = nome;
        desenharCategorias();
        desenharDispositivos();
      };
      return b;
    }),
  );
}

function desenharDispositivos() {
  const visiveis = filtrar(estado.dispositivos, estado.categoria, $("busca").value);
  $("titulo-lista").textContent = estado.categoria || "Todo o hardware";
  $("descricao-lista").textContent = descricaoCategoria(estado.categoria);
  $("dispositivos").replaceChildren(
    ...visiveis.map((d) => {
      const cartao = criar("article");
      cartao.append(criar("span", d.categoria, "selo"));
      const s = situacao(d, estado.atualizacoes);
      if (s) cartao.append(" ", selo(s));
      cartao.append(criar("h3", d.nome), criar("p", d.fabricante));
      if (d.versao) {
        cartao.append(criar("p", `Driver ${d.versao}${d.data ? ` · ${d.data}` : ""}`));
      }
      if (d.problema !== 0) cartao.append(criar("p", explicacaoProblema(d.problema)));
      return cartao;
    }),
  );
  if (!visiveis.length && estado.dispositivos.length) {
    $("dispositivos").append(criar("p", "Nenhuma peça encontrada.", "suave"));
  }
}

function versao(rotulo, valor) {
  const caixa = criar("div");
  caixa.append(criar("span", rotulo, "suave"), criar("strong", valor || "—"));
  return caixa;
}

function desenharFabricantes() {
  $("fabricantes").replaceChildren(
    ...porUrgencia(estado.fabricantes).map((f) => {
      const cartao = criar("article", "", f.situacao);
      const versoes = criar("div", "", "versoes");
      versoes.append(versao("Instalada", f.instalado), versao("Mais recente", f.disponivel));
      cartao.append(
        criar("span", f.tipo, "selo"),
        " ",
        selo(seloFabricante(f.situacao)),
        criar("h3", f.componente),
        versoes,
        criar("p", f.data ? `${f.explicacao} Publicada em ${f.data}.` : f.explicacao),
      );
      if (f.acao) {
        const b = criar("button", textoDaAcao(), "acao");
        b.disabled = estado.ocupado;
        b.onclick = () => instalarDoFabricante(f, cartao);
        cartao.append(b);
      } else if (f.url && f.situacao !== "emDia") {
        cartao.append(link(f.url, "Abrir o site oficial", "botao"));
      }
      return cartao;
    }),
  );
}

function desenharAtualizacoes() {
  $("atualizacoes").replaceChildren(
    ...estado.atualizacoes.map((a) => {
      const caixa = criar("input");
      caixa.type = "checkbox";
      caixa.checked = estado.marcadas.has(a.id);
      caixa.onchange = () => {
        if (caixa.checked) estado.marcadas.add(a.id);
        else estado.marcadas.delete(a.id);
        atualizarBotao();
      };
      const info = criar("span", "", "info");
      info.append(criar("strong", a.titulo));
      const pecas = pecasDaAtualizacao(a, estado.dispositivos);
      if (pecas.length) {
        info.append(
          criar("small", `Atualiza: ${pecas.map((p) => p.nome).join(", ")}`),
          criar("small", descricaoCategoria(pecas[0].categoria)),
        );
      }
      if (a.data) info.append(criar("small", `Versão publicada em ${a.data}`));
      const rotulo = criar("label");
      rotulo.append(
        caixa,
        info,
        selo(a.firmware ? { texto: "BIOS/firmware", tipo: "risco" } : { texto: "Driver", tipo: "" }),
      );
      const item = criar("li");
      item.append(rotulo);
      return item;
    }),
  );
  atualizarBotao();
}

async function carregarHardware() {
  const pc = await api("hardware");
  estado.dispositivos = pc.dispositivos;
  estado.administrador = pc.administrador;
  $("modelo").textContent = nomeDoComputador(pc.fabricante, pc.modelo);
  $("resumo").replaceChildren(`Placa-mãe ${pc.placaMae} · BIOS ${pc.bios} (${pc.biosData}) `);
  if (pc.suporte) $("resumo").append(link(pc.suporte, "Suporte do fabricante"));
  if (!pc.administrador) {
    avisar("Você pode verificar tudo assim. Para instalar, feche o Zênite e abra como administrador.");
  }
  desenharFicha(pc);
  desenharCategorias();
  desenharDispositivos();
  desenharTotais();
}

function desenharFicha(pc) {
  const itens = [
    { rotulo: "Computador", valor: nomeDoComputador(pc.fabricante, pc.modelo) },
    { rotulo: "Placa-mãe", valor: pc.placaMae },
    { rotulo: "BIOS", valor: `${pc.bios} (${pc.biosData})` },
    ...pc.ficha,
  ];
  $("ficha").replaceChildren(
    ...itens.map(({ rotulo, valor }) => {
      const item = criar("div");
      item.append(criar("dt", rotulo), criar("dd", valor));
      return item;
    }),
  );
}

async function carregarWindows() {
  $("estado").textContent = "Procurando drivers. Pode levar alguns minutos…";
  try {
    estado.atualizacoes = await api("atualizacoes");
  } catch (e) {
    $("estado").textContent = "Não foi possível consultar o Windows Update.";
    throw e;
  }
  // Firmware nunca vem marcado: a escolha precisa ser explícita.
  estado.atualizacoes.filter((a) => !a.firmware).forEach((a) => estado.marcadas.add(a.id));
  $("estado").textContent = estado.atualizacoes.length
    ? "Marque o que deseja instalar."
    : "Tudo certo: o Windows Update não tem drivers pendentes.";
  desenharAtualizacoes();
  desenharDispositivos();
  desenharTotais();
}

async function carregarFabricantes() {
  $("fabricantes").replaceChildren(criar("p", "Comparando versões…", "suave"));
  try {
    estado.fabricantes = await api("fabricantes");
  } catch (e) {
    $("fabricantes").replaceChildren(criar("p", "Não foi possível consultar os fabricantes.", "suave"));
    throw e;
  }
  desenharFabricantes();
  desenharTotais();
}

async function verificar() {
  ocupar(true);
  avisar("");
  estado.atualizacoes = [];
  estado.fabricantes = [];
  estado.marcadas.clear();
  estado.verificado = false;
  desenharAtualizacoes();
  $("plano").replaceChildren();
  $("pendentes").replaceChildren();
  $("tudo-estado").textContent = "Aguarde a verificação terminar.";
  for (const nome of ["hardware", "windows", "fabricantes"]) $(`passo-${nome}`).className = "";
  try {
    await passo("hardware", carregarHardware);
    // As duas consultas são independentes: a falha de uma não interrompe a outra.
    const resultados = await Promise.allSettled([
      passo("windows", carregarWindows),
      passo("fabricantes", carregarFabricantes),
    ]);
    const falha = resultados.find((r) => r.status === "rejected");
    if (falha) avisar(falha.reason.message);
    estado.verificado = !falha;
    if (falha) $("tudo-estado").textContent = "A verificação ficou incompleta. Verifique novamente.";
    else if (!estado.administrador) $("tudo-estado").textContent = "Abra como administrador para atualizar.";
    else $("tudo-estado").textContent = "Instala drivers e, se houver, a BIOS, com a sua confirmação.";
  } catch (e) {
    avisar(e.message);
  } finally {
    ocupar(false);
  }
}

// Mostra o que será feito e devolve a palavra digitada, ou null se cancelar.
function pedirConfirmacao(linhas, firmware) {
  $("resumo-instalacao").replaceChildren(...linhas.map((l) => criar("li", l)));
  $("palavra").textContent = palavraDeConfirmacao([{ firmware }]);
  $("risco").hidden = !firmware;
  $("resposta").value = "";
  $("confirmar").disabled = true;
  $("confirmacao").returnValue = "";
  $("confirmacao").showModal();
  return new Promise((resolver) => {
    $("confirmacao").onclose = () =>
      resolver($("confirmacao").returnValue === "confirmar" ? $("palavra").textContent : null);
  });
}

// Mostra o andamento do download a cada segundo, até o relógio ser parado.
function acompanhar(texto, barra) {
  return setInterval(async () => {
    const p = await api("progresso").catch(() => null);
    if (!p || !p.fase) return;
    texto.textContent = textoDoProgresso(p);
    if (p.total) {
      barra.max = p.total;
      barra.value = p.baixado;
    } else {
      barra.removeAttribute("value");
    }
  }, 1000);
}

async function atualizarTudo() {
  ocupar(true);
  avisar("");
  try {
    const plano = await api("plano");
    $("pendentes").replaceChildren(...plano.pendentes.map((p) => criar("li", p)));
    if (!plano.etapas.length) {
      $("tudo-estado").textContent = "Não há nada que o Zênite possa instalar agora.";
      return;
    }
    const itens = (firmware) =>
      plano.etapas.filter((e) => e.firmware === firmware).flatMap((e) => e.itens);
    const palavras = { drivers: null, firmware: null };
    if (itens(false).length) {
      palavras.drivers = await pedirConfirmacao(itens(false), false);
      if (palavras.drivers === null) return;
    }
    if (itens(true).length) palavras.firmware = await pedirConfirmacao(itens(true), true);

    const linhas = plano.etapas.map((e) => {
      const li = criar("li");
      li.append(criar("strong", e.nome), criar("small", "Aguardando"));
      return li;
    });
    $("plano").replaceChildren(...linhas);
    $("tudo-estado").textContent = "Atualizando. Não desligue o computador.";
    const barra = criar("progress");
    let relogio;
    const falhas = await executarPlano(plano.etapas, palavras, api, (i, situacao, texto) => {
      clearInterval(relogio);
      const [, detalhe] = linhas[i].children;
      linhas[i].className = situacao;
      detalhe.textContent = texto;
      barra.remove();
      if (situacao === "andando") {
        barra.removeAttribute("value");
        linhas[i].append(barra);
        relogio = acompanhar(detalhe, barra);
      }
    });
    $("tudo-estado").textContent = falhas
      ? "Terminado com falhas. Veja cada etapa abaixo."
      : "Terminado. Reinicie o computador e verifique novamente.";
    // O que foi instalado já não está pendente: só vale repetir depois de verificar.
    estado.verificado = false;
  } catch (e) {
    avisar(e.message);
  } finally {
    ocupar(false);
  }
}

// Sem internet o aviso simplesmente não aparece.
async function verificarVersao() {
  const v = await api("versao").catch(() => null);
  if (!v) return;
  $("versao").textContent = `Versão ${v.atual}`;
  $("novidade").hidden = !v.nova;
  if (v.nova) $("novidade-texto").textContent = `O Zênite ${v.nova} está disponível.`;
}

async function atualizarZenite() {
  ocupar(true);
  avisar("");
  const barra = criar("progress");
  $("novidade-texto").textContent = "Baixando a nova versão…";
  $("novidade").append(barra);
  const relogio = acompanhar($("novidade-texto"), barra);
  try {
    await api("atualizar-zenite", "");
    document.body.replaceChildren(
      criar("main", "Zênite atualizado. A nova versão está abrindo em outra janela."),
    );
    window.close();
  } catch (e) {
    $("novidade-texto").textContent = "A atualização não foi concluída. A versão atual continua igual.";
    avisar(e.message);
    ocupar(false);
  } finally {
    clearInterval(relogio);
    barra.remove();
  }
}

async function instalarDoFabricante(f, cartao) {
  const palavra = await pedirConfirmacao(resumoDaOferta(f), f.tipo === "BIOS");
  if (palavra === null) return;
  ocupar(true);
  avisar("");
  const barra = criar("progress");
  const andamento = criar("p", "Preparando…", "andamento");
  andamento.setAttribute("aria-live", "polite");
  cartao.append(andamento, barra);
  const relogio = acompanhar(andamento, barra);
  try {
    const r = await api("fabricante", `id=${f.id}&confirmacao=${palavra}`);
    andamento.textContent = r.mensagem;
    cartao.querySelector(".acao").remove();
  } catch (e) {
    andamento.textContent = `Não foi possível concluir. ${e.message}`;
    avisar(e.message);
  } finally {
    clearInterval(relogio);
    barra.remove();
    ocupar(false);
  }
}

$("instalar").onclick = async () => {
  const lista = escolhidas();
  const palavra = await pedirConfirmacao(lista.map((a) => a.titulo), lista.some((a) => a.firmware));
  if (palavra !== null) instalarSelecionadas(palavra);
};

$("resposta").oninput = () => {
  // "sim" e "SIM " valem: o que importa é a intenção de quem digitou.
  $("confirmar").disabled = $("resposta").value.trim().toUpperCase() !== $("palavra").textContent;
};

async function instalarSelecionadas(palavra) {
  const ids = escolhidas().map((a) => a.id).join(",");
  ocupar(true);
  avisar("");
  $("estado").textContent = "Criando ponto de restauração e instalando. Não desligue o computador…";
  try {
    const r = await api("instalar", `ids=${ids}&confirmacao=${palavra}`);
    const linhas = r.itens.map((i) => criar("li", `${i.ok ? "✔ Instalado" : "✖ Falhou"}: ${i.titulo}`));
    $("atualizacoes").replaceChildren(...linhas);
    $("estado").textContent = r.reiniciar
      ? "Concluído. Reinicie o computador para terminar."
      : "Concluído.";
    estado.marcadas.clear();
    estado.atualizacoes = pendentes(estado.atualizacoes, r.itens);
    desenharDispositivos();
    desenharTotais();
  } catch (e) {
    $("estado").textContent = "A instalação não foi concluída.";
    avisar(e.message);
  } finally {
    ocupar(false);
  }
}

$("atualizar-tudo").onclick = atualizarTudo;
$("atualizar-zenite").onclick = atualizarZenite;
$("busca").oninput = desenharDispositivos;
$("verificar").onclick = verificar;
$("sair").onclick = async () => {
  try {
    await api("sair", "");
    document.body.replaceChildren(criar("main", "Zênite encerrado. Pode fechar esta janela."));
    window.close();
  } catch (e) {
    avisar(e.message);
  }
};

verificarVersao();
verificar();
