"use strict";
/* global contarCategorias, filtrar, situacao, palavraDeConfirmacao, pendentes */

const token = location.hash.slice(1);
const $ = (id) => document.getElementById(id);
const estado = {
  dispositivos: [],
  atualizacoes: [],
  marcadas: new Set(),
  categoria: "",
  ocupado: false,
};

// Todo texto vindo do sistema entra como texto, nunca como HTML.
function criar(tag, texto, classe) {
  const e = document.createElement(tag);
  if (texto) e.textContent = texto;
  if (classe) e.className = classe;
  return e;
}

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

function ocupar(valor) {
  estado.ocupado = valor;
  $("verificar").disabled = valor;
  atualizarBotao();
}

const escolhidas = () =>
  estado.atualizacoes.filter((a) => estado.marcadas.has(a.id));

function atualizarBotao() {
  const n = escolhidas().length;
  $("instalar").disabled = estado.ocupado || n === 0;
  $("instalar").textContent = n ? `Instalar selecionadas (${n})` : "Instalar selecionadas";
}

function desenharCategorias() {
  const itens = [["", estado.dispositivos.length], ...contarCategorias(estado.dispositivos)];
  $("categorias").replaceChildren(
    ...itens.map(([nome, total]) => {
      const b = criar("button");
      b.append(criar("span", nome || "Tudo"), criar("span", String(total)));
      b.setAttribute("aria-current", String(estado.categoria === nome));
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
  $("dispositivos").replaceChildren(
    ...visiveis.map((d) => {
      const cartao = criar("article");
      cartao.append(criar("span", d.categoria, "selo"));
      const s = situacao(d, estado.atualizacoes);
      if (s) cartao.append(" ", criar("span", s.texto, s.risco ? "selo risco" : "selo"));
      cartao.append(criar("h3", d.nome), criar("p", d.fabricante));
      if (d.versao) {
        cartao.append(criar("p", `Driver ${d.versao}${d.data ? ` · ${d.data}` : ""}`));
      }
      if (d.suporte) cartao.append(link(d.suporte, "Driver no site do fabricante"));
      return cartao;
    }),
  );
  if (!visiveis.length && estado.dispositivos.length) {
    $("dispositivos").append(criar("p", "Nenhuma peça encontrada.", "suave"));
  }
}

function link(url, texto) {
  const a = criar("a", texto);
  a.href = url;
  a.target = "_blank";
  a.rel = "noopener noreferrer";
  return a;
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
      const rotulo = criar("label");
      rotulo.append(
        caixa,
        criar("span", a.titulo),
        criar("span", a.firmware ? "BIOS/firmware" : "Driver", a.firmware ? "selo risco" : "selo"),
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
  $("modelo").textContent = `${pc.fabricante} ${pc.modelo}`;
  $("resumo").replaceChildren(
    `Placa-mãe ${pc.placaMae} · BIOS ${pc.bios} (${pc.biosData}) `,
  );
  if (pc.suporte) $("resumo").append(link(pc.suporte, "Suporte do fabricante"));
  if (!pc.administrador) {
    avisar("Para instalar atualizações, feche o Zênite e abra como administrador.");
  }
  desenharCategorias();
  desenharDispositivos();
}

async function carregarAtualizacoes() {
  $("estado").textContent = "Consultando o Windows Update. Pode levar alguns minutos…";
  estado.atualizacoes = [];
  estado.marcadas.clear();
  desenharAtualizacoes();
  try {
    estado.atualizacoes = await api("atualizacoes");
  } catch (e) {
    $("estado").textContent = "Não foi possível consultar o Windows Update.";
    throw e;
  }
  // Firmware nunca vem marcado: a escolha precisa ser explícita.
  estado.atualizacoes.filter((a) => !a.firmware).forEach((a) => estado.marcadas.add(a.id));
  $("estado").textContent = estado.atualizacoes.length
    ? `${estado.atualizacoes.length} atualização(ões) disponível(is).`
    : "O Windows Update não tem drivers pendentes. Confira também o site do fabricante.";
  desenharAtualizacoes();
  desenharDispositivos();
}

async function verificar() {
  ocupar(true);
  avisar("");
  try {
    await carregarHardware();
    await carregarAtualizacoes();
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
