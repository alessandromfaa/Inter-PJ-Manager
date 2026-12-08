import { useRef, useState } from "react";
import { flushSync } from "react-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { BarChart3, Printer, RefreshCw, UsersRound } from "lucide-react";
import { Button } from "../components/button";
import { api, ApiError, brl } from "../services/api";

type Item = { funcionario_id: string; nome: string; faltas_injustificadas: number; faltas_justificadas: number; desconto_faltas_centavos: string; total_centavos: string; situacao: string };
type Impressao = { itens: Item[]; pagamento: string; gerado: string };
const situacoes: Record<string, string> = { PREVIA: "Prévia", FECHADA: "Fechada", AGUARDANDO_APROVACAO: "Aguardando aprovação", APROVADO_MOCK: "Aprovado MOCK", AGENDADO_MOCK: "Agendado MOCK", LIQUIDADO_MOCK: "Liquidação simulada" };
const dataBr = (data: string) => data.split("-").reverse().join("/");
export function periodo(pagamento: string) {
  const [ano, mes, dia] = pagamento.split("-").map(Number);
  if (dia === 20) return `06/${String(mes).padStart(2, "0")}/${ano} a ${dataBr(pagamento)}`;
  const mesAnterior = mes === 1 ? 12 : mes - 1;
  const anoAnterior = mes === 1 ? ano - 1 : ano;
  return `21/${String(mesAnterior).padStart(2, "0")}/${anoAnterior} a ${dataBr(pagamento)}`;
}
const total = (itens: Item[]) => itens.reduce((soma, item) => soma + BigInt(item.total_centavos), 0n);

export function FolhaRelatorio({ companyId, pagamento, alterarData, habilitado, bloqueado, selecionar }: { companyId: string; pagamento: string; alterarData: (data: string) => void; habilitado: boolean; bloqueado: boolean; selecionar: (id: string) => void }) {
  const [impressao, setImpressao] = useState<Impressao | null>(null);
  const [imprimindo, setImprimindo] = useState(false);
  const [resultadoLote, setResultadoLote] = useState<{ pagamento: string; criados: number; ignorados: number } | null>(null);
  const [resultadoFechamento, setResultadoFechamento] = useState<{ pagamento: string; criados: number; ignorados: number } | null>(null);
  const [calculandoRevisao, setCalculandoRevisao] = useState(false);
  const [erroRevisao, setErroRevisao] = useState("");
  const tentativa = useRef<{ pagamento: string; chave: string } | null>(null);
  const tentativaFechamento = useRef<{ pagamento: string; revisao: string; chave: string } | null>(null);
  const cache = useQueryClient();
  const preparar = useMutation({ mutationFn: (body: { pagamento: string; idempotencia: string }) => api<{ criados: number; ignorados: number }>("mock/folha/pagamentos/preparar-lote", body), onSuccess: async (resultado, body) => { tentativa.current = null; setResultadoLote({ pagamento: body.pagamento, ...resultado }); await Promise.all([cache.invalidateQueries({ queryKey: ["folha-relatorio", companyId] }), cache.invalidateQueries({ queryKey: ["folha-pagamento", companyId] })]); } });
  const fechar = useMutation({ mutationFn: (body: { pagamento: string; idempotencia: string; revisao: string }) => api<{ criados: number; ignorados: number }>("mock/folha/fechamentos/lote", body), onSuccess: async (resultado, body) => { tentativaFechamento.current = null; setErroRevisao(""); setResultadoFechamento({ pagamento: body.pagamento, ...resultado }); await Promise.all([cache.invalidateQueries({ queryKey: ["folha-relatorio", companyId] }), cache.invalidateQueries({ queryKey: ["folha-fechamento", companyId] }), cache.invalidateQueries({ queryKey: ["folha-previa", companyId] })]); }, onError: (error) => setErroRevisao(error instanceof ApiError && error.status === 409 ? "A equipe ou os valores mudaram. Atualize o relatório e confira antes de fechar novamente." : "Não foi possível fechar o lote. Repita sem alterar os dados para recuperar a solicitação.") });
  const relatorio = useQuery({ queryKey: ["folha-relatorio", companyId, pagamento], queryFn: () => api<Item[]>(`mock/folha/relatorio?pagamento=${encodeURIComponent(pagamento)}`), enabled: habilitado });
  const itens = relatorio.isSuccess && !relatorio.isFetching ? relatorio.data : undefined;
  const faltas = itens?.reduce((soma, item) => soma + item.faltas_injustificadas, 0) ?? 0;
  const maior = itens?.reduce((max, item) => BigInt(item.total_centavos) > max ? BigInt(item.total_centavos) : max, 0n) ?? 0n;
  const elegiveis = itens?.filter((item) => item.situacao === "FECHADA" && BigInt(item.total_centavos) > 0n && BigInt(item.total_centavos) <= 10_000_000n).length ?? 0;
  const previas = itens?.filter((item) => item.situacao === "PREVIA").length ?? 0;
  const emOperacao = preparar.isPending || fechar.isPending || calculandoRevisao || imprimindo;

  async function fecharQuinzenas() {
    if (!itens?.length) return;
    setCalculandoRevisao(true);
    setErroRevisao("");
    try {
      const dados = new TextEncoder().encode(JSON.stringify(itens));
      const digest = await crypto.subtle.digest("SHA-256", dados);
      const revisao = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
      if (tentativaFechamento.current?.pagamento !== pagamento || tentativaFechamento.current.revisao !== revisao) tentativaFechamento.current = { pagamento, revisao, chave: crypto.randomUUID() };
      fechar.mutate({ pagamento, revisao, idempotencia: tentativaFechamento.current.chave });
    } catch { setErroRevisao("Não foi possível verificar o relatório. Atualize a página e tente novamente."); }
    finally { setCalculandoRevisao(false); }
  }

  async function imprimir() {
    setImprimindo(true);
    try {
      const atualizado = await relatorio.refetch();
      if (atualizado.isError || !atualizado.data) return;
      flushSync(() => setImpressao({ itens: atualizado.data, pagamento, gerado: new Date().toLocaleString("pt-BR") }));
      const limpar = () => { document.body.classList.remove("imprimindo-folha"); setImpressao(null); };
      document.body.classList.add("imprimindo-folha");
      window.addEventListener("afterprint", limpar, { once: true });
      try { window.print(); } catch (error) { limpar(); window.removeEventListener("afterprint", limpar); throw error; }
    } finally { setImprimindo(false); }
  }

  return <>
    <section className="folha-card folha-report" aria-labelledby="folha-report-title">
      <div className="folha-section-header"><div className="folha-title"><span className="folha-icon folha-icon-blue"><BarChart3 size={20} aria-hidden="true" /></span><div><h3 id="folha-report-title">Visão da equipe</h3><p>Compare os valores da quinzena e abra cada cadastro</p></div></div><div className="folha-report-actions"><Button variant="outline" disabled={!habilitado || relatorio.isFetching || bloqueado || emOperacao} onClick={() => void relatorio.refetch()}><RefreshCw size={16} aria-hidden="true" /> Atualizar</Button><Button disabled={!itens?.length || bloqueado || emOperacao} onClick={() => void imprimir()}><Printer size={16} aria-hidden="true" /> Imprimir relatório</Button></div></div>
      <div className="folha-report-date"><label>Data do relatório<input type="date" value={pagamento} disabled={bloqueado || emOperacao} onChange={(event) => alterarData(event.target.value)} /></label><p>Selecione uma data de pagamento no dia 05 ou 20.</p></div>
      {!habilitado ? <div className="folha-history-empty">Escolha o dia 05 ou 20 para visualizar a equipe.</div> : relatorio.isFetching ? <p className="folha-hint" role="status">Atualizando relatório da equipe…</p> : relatorio.isError ? <p role="alert" className="folha-alert">Não foi possível carregar o relatório. Atualize para tentar novamente.</p> : itens && itens.length === 0 ? <div className="folha-history-empty">Cadastre funcionários fictícios para montar o relatório.</div> : itens && <>
        <div className="folha-report-kpis"><div><span>Funcionários</span><strong>{itens.length}</strong><small>na equipe</small></div><div><span>Faltas injustificadas</span><strong>{faltas}</strong><small>na quinzena</small></div><div><span>Total apurado</span><strong>{brl(total(itens).toString())}</strong><small>prévia e valores fechados</small></div></div>
        <details className="folha-bulk-close"><summary>Fechar quinzenas em lote</summary><p>Serão fechadas {previas} {previas === 1 ? "prévia" : "prévias"}. Confira os valores abaixo: não há reabertura nesta versão. As quinzenas já fechadas serão preservadas.</p><Button variant="outline" disabled={!previas || bloqueado || emOperacao} onClick={() => void fecharQuinzenas()}>Confirmar fechamento em lote</Button></details>
        {erroRevisao && <p role="alert" className="folha-alert">{erroRevisao}</p>}
        {resultadoFechamento?.pagamento === pagamento && <p role="status" className="folha-hint">{resultadoFechamento.criados} quinzenas fechadas; {resultadoFechamento.ignorados} já estavam fechadas.</p>}
        <div className="folha-bulk"><div><strong>Preparar pagamentos fictícios</strong><p>{elegiveis} {elegiveis === 1 ? "quinzena fechada disponível" : "quinzenas fechadas disponíveis"}. Cada solicitação exige aprovação individual; nenhum dinheiro é enviado.</p></div><Button variant="outline" disabled={!elegiveis || bloqueado || emOperacao} onClick={() => { if (tentativa.current?.pagamento !== pagamento) tentativa.current = { pagamento, chave: crypto.randomUUID() }; preparar.mutate({ pagamento, idempotencia: tentativa.current.chave }); }}>Preparar em lote</Button></div>
        {preparar.isError && <p role="alert" className="folha-alert">Não foi possível preparar o lote. Repita sem mudar a data para recuperar a mesma solicitação.</p>}
        {resultadoLote?.pagamento === pagamento && <p role="status" className="folha-hint">{resultadoLote.criados} solicitações criadas; {resultadoLote.ignorados} funcionários ignorados por não estarem elegíveis ou já possuírem solicitação.</p>}
        <div className="folha-report-chart"><div className="folha-report-chart-title"><UsersRound size={17} aria-hidden="true" /><strong>Valores por funcionário</strong><span>Pagamento em {dataBr(pagamento)}</span></div><div className="folha-bars" role="region" aria-label="Gráfico de valores por funcionário" tabIndex={0}>{itens.map((item) => { const valor = BigInt(item.total_centavos); const largura = maior > 0n && valor > 0n ? Number(valor * 100n / maior) : 0; return <div className="folha-bar-row" key={item.funcionario_id}><span title={item.nome}>{item.nome}</span><div className="folha-bar-track" aria-hidden="true"><div style={{ width: `${largura}%` }} /></div><strong>{brl(item.total_centavos)}</strong></div>; })}</div></div>
        <div className="folha-report-table-wrap" role="region" aria-label="Tabela do relatório da equipe" tabIndex={0}><table className="folha-report-table"><caption>Relatório da equipe para {dataBr(pagamento)}</caption><thead><tr><th>Funcionário</th><th>Faltas injust.</th><th>Faltas justific.</th><th>Desconto de faltas</th><th>Valor a receber</th><th>Situação</th><th>Ação</th></tr></thead><tbody>{itens.map((item) => <tr key={item.funcionario_id}><td>{item.nome}</td><td>{item.faltas_injustificadas}</td><td>{item.faltas_justificadas}</td><td>{brl(item.desconto_faltas_centavos)}</td><td>{brl(item.total_centavos)}</td><td>{situacoes[item.situacao] ?? "Indisponível"}</td><td><button type="button" className="folha-report-link" aria-label={`Ver lançamentos de ${item.nome}`} disabled={bloqueado} onClick={() => selecionar(item.funcionario_id)}>Ver lançamentos</button></td></tr>)}</tbody></table></div>
        <p className="folha-report-footnote">Período dos lançamentos: {periodo(pagamento)}. Valores negativos indicam descontos maiores que a base e a produção. Prévia não é fechamento nem pagamento. Dados exclusivamente fictícios.</p>
      </>}
    </section>
    {impressao && <section className="folha-print-area" aria-hidden="true"><h1>Relatório de folha — MOCK</h1><p>Pagamento: {dataBr(impressao.pagamento)} · Gerado em {impressao.gerado}</p><p>Período dos lançamentos: {periodo(impressao.pagamento)}</p><p>Dados fictícios. Prévia não é pagamento; liquidação simulada não representa crédito bancário.</p><table><thead><tr><th>Funcionário</th><th>Faltas injust.</th><th>Faltas justific.</th><th>Desconto</th><th>Valor a receber</th><th>Situação</th></tr></thead><tbody>{impressao.itens.map((item) => <tr key={item.funcionario_id}><td>{item.nome}</td><td>{item.faltas_injustificadas}</td><td>{item.faltas_justificadas}</td><td>{brl(item.desconto_faltas_centavos)}</td><td>{brl(item.total_centavos)}</td><td>{situacoes[item.situacao] ?? "Indisponível"}</td></tr>)}</tbody><tfoot><tr><th colSpan={4}>Total apurado</th><th>{brl(total(impressao.itens).toString())}</th><th /></tr></tfoot></table><p>Valores negativos indicam descontos maiores que a base e a produção.</p></section>}
  </>;
}
