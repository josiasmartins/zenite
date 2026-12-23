"use strict";
/* global descricaoCategoria, explicacaoProblema, nomeDoComputador, contarCategorias, filtrar,
   pecasDaAtualizacao, situacao, seloFabricante, totais, porUrgencia, pendentes, palavraDeConfirmacao */

const token = location.hash.slice(1);
const $ = (id) => document.getElementById(id);
const estado = {
  dispositivos: [],
  atualizacoes: [],
  fabricantes: [],
  marcadas: new Set(),
  categoria: "",
  ocupado: false,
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
      if (f.url && f.situacao !== "emDia") {
        const texto = f.situacao === "desatualizado" ? "Baixar no site oficial" : "Abrir o site oficial";
        cartao.append(link(f.url, texto, "botao"));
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
  $("modelo").textContent = nomeDoComputador(pc.fabricante, pc.modelo);
  $("resumo").replaceChildren(`Placa-mãe ${pc.placaMae} · BIOS ${pc.bios} (${pc.biosData}) `);
  if (pc.suporte) $("resumo").append(link(pc.suporte, "Suporte do fabricante"));
  if (!pc.administrador) {
    avisar("Você pode verificar tudo assim. Para instalar, feche o Zênite e abra como administrador.");
  }
  desenharCategorias();
  desenharDispositivos();
  desenharTotais();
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
  desenharAtualizacoes();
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
  } catch (e) {
    avisar(e.message);
  } finally {
    ocupar(false);
  }
}

$("instalar").onclick = () => {
  const lista = escolhidas();
  $("resumo-instalacao").replaceChildren(...lista.map((a) => criar("li", a.titulo)));
  $("palavra").textContent = palavraDeConfirmacao(lista);
  $("risco").hidden = !lista.some((a) => a.firmware);
  $("resposta").value = "";
  $("confirmar").disabled = true;
  $("confirmacao").returnValue = "";
  $("confirmacao").showModal();
};

$("resposta").oninput = () => {
  $("confirmar").disabled = $("resposta").value !== $("palavra").textContent;
};

$("confirmacao").onclose = async () => {
  if ($("confirmacao").returnValue !== "confirmar") return;
  const ids = escolhidas().map((a) => a.id).join(",");
  ocupar(true);
  avisar("");
  $("estado").textContent = "Criando ponto de restauração e instalando. Não desligue o computador…";
  try {
    const r = await api("instalar", `ids=${ids}&confirmacao=${$("resposta").value}`);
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
};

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

verificar();
