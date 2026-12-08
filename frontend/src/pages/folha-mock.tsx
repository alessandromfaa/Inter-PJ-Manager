import { useRef, useState, type FormEvent } from "react";
import { flushSync } from "react-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button } from "../components/button";
import { FolhaRelatorio, periodo } from "./folha-relatorio";
import { FolhaDocumentos } from "./folha-documentos";
import { CalendarDays, Check, CircleDollarSign, Clock3, FileText, LockKeyhole, Plus, ShieldCheck, UserRound, UsersRound, WalletCards } from "lucide-react";
import { api, ApiError, brl, type Identity } from "../services/api";
import { pagamentoDaQuinzena, preverQuinzena, salarioNaData, type LancamentoQuinzena } from "../services/quinzena";

function centavos(value: string): bigint {
  if (!/^\d+(,\d{1,2})?$/.test(value)) throw new Error("Informe valores como 1500,00.");
  const [inteiro, decimal = ""] = value.split(",");
  return BigInt(inteiro) * 100n + BigInt(decimal.padEnd(2, "0"));
}

type Funcionario = { id: string; nome: string; salario_centavos: string };
type Registro = { id: string; funcionario_id: string; tipo: LancamentoQuinzena["tipo"]; data: string; valor_centavos: string | null; cancelado: boolean };
type Salario = { funcionario_id: string; vigente_a_partir: string; salario_centavos: string };
type Previa = { base: string; faltas: string; adiantamentos: string; producao: string; total: string; ajuste: string; justificativa_ajuste: string | null };
type PagamentoFolha = { id: string; funcionario_id: string; pagamento: string; chave_ficticia: string; valor_centavos: string; situacao: "AGUARDANDO_APROVACAO" | "APROVADO_MOCK" | "AGENDADO_MOCK" | "LIQUIDADO_MOCK"; pode_aprovar: boolean; pode_agendar: boolean; pode_simular_liquidacao: boolean; envio_bancario: boolean; agendamento_bancario: boolean };

export function FolhaMock({ user }: { user: Identity }) {
  const cache = useQueryClient();
  const tentativaEdicao = useRef<{ dados: string; chave: string } | null>(null);
  const tentativaFuncionario = useRef<{ dados: string; chave: string } | null>(null);
  const tentativaLancamento = useRef<{ dados: string; chave: string } | null>(null);
  const tentativasCancelamento = useRef(new Map<string, string>());
  const tentativaSalario = useRef<{ dados: string; chave: string } | null>(null);
  const tentativaFechamento = useRef<{ dados: string; chave: string } | null>(null);
  const tentativaAjuste = useRef<{ dados: string; chave: string } | null>(null);
  const tentativaPagamento = useRef<{ dados: string; chave: string } | null>(null);
  const tentativaLiquidacao = useRef<{ id: string; chave: string } | null>(null);
  const tentativaAgendamento = useRef<{ id: string; chave: string } | null>(null);
  const tentativaAprovacao = useRef<{ id: string; chave: string } | null>(null);
  const [funcionarioId, setFuncionarioId] = useState("");
  const funcionarios = useQuery({ queryKey: ["folha-funcionarios", user.company_id], queryFn: () => api<Funcionario[]>("mock/folha/funcionarios"), enabled: user.roles.includes("ADMIN") });
  const registros = useQuery({ queryKey: ["folha-lancamentos", user.company_id, funcionarioId], queryFn: () => api<Registro[]>(`mock/folha/lancamentos?funcionario_id=${encodeURIComponent(funcionarioId)}`), enabled: !!funcionarioId && user.roles.includes("ADMIN") });
  const salarios = useQuery({ queryKey: ["folha-salarios", user.company_id, funcionarioId], queryFn: () => api<Salario[]>(`mock/folha/salarios?funcionario_id=${encodeURIComponent(funcionarioId)}`), enabled: !!funcionarioId && user.roles.includes("ADMIN") });
  const criarFuncionario = useMutation({ mutationFn: (body: { nome: string; salario_centavos: string; idempotencia: string }) => api<Funcionario>("mock/folha/funcionarios", body), onSuccess: async (funcionario) => { setFuncionarioId(funcionario.id); await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-funcionarios", user.company_id] }); } });
  const editarFuncionario = useMutation({ mutationFn: ({ id, ...body }: { id: string; nome_anterior: string; nome: string; idempotencia: string }) => api<Funcionario>(`mock/folha/funcionarios/${id}/editar`, body), onSuccess: async () => { await cache.invalidateQueries({ queryKey: ["folha-funcionarios", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); } });
  const criarRegistro = useMutation({ mutationFn: (body: { funcionario_id: string; tipo: string; data: string; valor_centavos: string | null; idempotencia: string }) => api<Registro>("mock/folha/lancamentos", body), onSuccess: async () => { await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-lancamentos", user.company_id, funcionarioId] }); await cache.invalidateQueries({ queryKey: ["folha-previa", user.company_id, funcionarioId] }); } });
  const cancelarRegistro = useMutation({ mutationFn: ({ id, chave }: { id: string; chave: string }) => api<void>(`mock/folha/lancamentos/${id}/cancelar`, { idempotencia: chave }, { allowEmpty: true }), onSuccess: async (_, { id }) => { tentativasCancelamento.current.delete(id); setErro(""); await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-lancamentos", user.company_id, funcionarioId] }); await cache.invalidateQueries({ queryKey: ["folha-previa", user.company_id, funcionarioId] }); }, onError: () => setErro("Não foi possível cancelar. Tente novamente para recuperar a mesma solicitação.") });
  const alterarSalario = useMutation({ mutationFn: (body: { funcionario_id: string; vigente_a_partir: string; salario_centavos: string; idempotencia: string }) => api<Salario>("mock/folha/salarios", body), onSuccess: async () => { await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-salarios", user.company_id, funcionarioId] }); await cache.invalidateQueries({ queryKey: ["folha-previa", user.company_id, funcionarioId] }); } });
  const [salario, setSalario] = useState("3000,00");
  const [pagamento, setPagamento] = useState("");
  const dataValida = pagamento !== "" && /-(05|20)$/.test(pagamento);
  const previaServidor = useQuery({ queryKey: ["folha-previa", user.company_id, funcionarioId, pagamento], queryFn: () => api<Previa>(`mock/folha/previa?funcionario_id=${encodeURIComponent(funcionarioId)}&pagamento=${encodeURIComponent(pagamento)}`), enabled: !!funcionarioId && dataValida && user.roles.includes("ADMIN") });
  const fechamento = useQuery({ queryKey: ["folha-fechamento", user.company_id, funcionarioId, pagamento], queryFn: () => api<Previa | null>(`mock/folha/fechamentos?funcionario_id=${encodeURIComponent(funcionarioId)}&pagamento=${encodeURIComponent(pagamento)}`), enabled: !!funcionarioId && dataValida && user.roles.includes("ADMIN") });
  const fechar = useMutation({ mutationFn: (body: { funcionario_id: string; pagamento: string; idempotencia: string }) => api<Previa>("mock/folha/fechamentos", body), onSuccess: async () => { tentativaFechamento.current = null; setErroPagamento(""); await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-fechamento", user.company_id, funcionarioId, pagamento] }); }, onError: () => setErroPagamento("Não foi possível fechar a folha. Repita a solicitação ou atualize a página para verificar o resultado.") });
  const ajustar = useMutation({ mutationFn: (body: { funcionario_id: string; pagamento: string; valor_final_centavos: string | null; justificativa: string; revisao: string; idempotencia: string; codigo_mfa: string }) => api<Previa>("mock/folha/ajustes", body), onSuccess: async () => { tentativaAjuste.current = null; setErroPagamento(""); await Promise.all([cache.invalidateQueries({ queryKey: ["folha-previa", user.company_id] }), cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] })]); }, onError: (error) => setErroPagamento(error instanceof ApiError && error.status === 409 ? "A prévia mudou ou foi fechada. Atualize e confira antes de ajustar." : "Não foi possível salvar o ajuste. Confira seu MFA e tente novamente.") });
  const pagamentoFolha = useQuery({ queryKey: ["folha-pagamento", user.company_id, funcionarioId, pagamento], queryFn: () => api<PagamentoFolha | null>(`mock/folha/pagamentos?funcionario_id=${encodeURIComponent(funcionarioId)}&pagamento=${encodeURIComponent(pagamento)}`), enabled: !!funcionarioId && dataValida && !!fechamento.data && user.roles.includes("ADMIN") });
  const solicitarPagamento = useMutation({ mutationFn: (body: { funcionario_id: string; pagamento: string; idempotencia: string }) => api<PagamentoFolha>("mock/folha/pagamentos", body), onSuccess: async () => { tentativaPagamento.current = null; setErroPagamento(""); await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-pagamento", user.company_id, funcionarioId, pagamento] }); }, onError: () => setErroPagamento("Não foi possível preparar o pagamento fictício. Confira o valor e tente novamente.") });
  const aprovarPagamento = useMutation({ mutationFn: (body: { id: string; funcionario_id: string; pagamento: string; valor_centavos: string; chave_idempotencia: string; codigo_mfa: string }) => api<PagamentoFolha>("mock/folha/pagamentos/aprovar", body), onSuccess: async () => { tentativaAprovacao.current = null; setErroPagamento(""); await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-pagamento", user.company_id, funcionarioId, pagamento] }); }, onError: () => setErroPagamento("Não foi possível aprovar. Confira seu código MFA e atualize a solicitação antes de tentar novamente.") });
  const agendarPagamento = useMutation({ mutationFn: (body: { id: string; funcionario_id: string; pagamento: string; valor_centavos: string; chave_idempotencia: string; codigo_mfa: string }) => api<PagamentoFolha>("mock/folha/pagamentos/agendar", body), onSuccess: async () => { tentativaAgendamento.current = null; setErroPagamento(""); await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-pagamento", user.company_id, funcionarioId, pagamento] }); }, onError: () => setErroPagamento("Não foi possível registrar o agendamento fictício. Confira seu MFA e tente novamente.") });
  const liquidarPagamento = useMutation({ mutationFn: (body: { id: string; funcionario_id: string; pagamento: string; valor_centavos: string; chave_idempotencia: string; codigo_mfa: string }) => api<PagamentoFolha>("mock/folha/pagamentos/simular-liquidacao", body), onSuccess: async () => { tentativaLiquidacao.current = null; setErroPagamento(""); await cache.invalidateQueries({ queryKey: ["folha-relatorio", user.company_id] }); await cache.invalidateQueries({ queryKey: ["folha-pagamento", user.company_id, funcionarioId, pagamento] }); }, onError: () => setErroPagamento("Não foi possível simular a liquidação. Confira seu MFA e tente novamente.") });
  const [lancamentos, setLancamentos] = useState<LancamentoQuinzena[]>([]);
  const [erro, setErro] = useState("");
  const [erroEdicao, setErroEdicao] = useState("");
  const [erroPagamento, setErroPagamento] = useState("");
  const [impressaoIndividual, setImpressaoIndividual] = useState<{ nome: string; pagamento: string; valores: Previa; fechado: boolean } | null>(null);
  const [imprimindoIndividual, setImprimindoIndividual] = useState(false);
  const selecionado = funcionarios.data?.find((item) => item.id === funcionarioId);
  const valores = selecionado ? (registros.data ?? []).filter((item) => !item.cancelado).map((item) => ({ tipo: item.tipo, data: item.data, valorCentavos: item.valor_centavos === null ? undefined : BigInt(item.valor_centavos) })) : lancamentos;
  let previa: ReturnType<typeof preverQuinzena> | undefined;
  let erroPrevia = "";
  if (pagamento && !selecionado) {
    try { previa = preverQuinzena(centavos(salario), pagamento, valores); }
    catch (e) { erroPrevia = e instanceof Error ? e.message : "Não foi possível calcular."; }
  }
  const resultado = selecionado ? (fechamento.isSuccess && fechamento.data ? fechamento.data : previaServidor.isSuccess && !previaServidor.isFetching ? previaServidor.data : undefined) : previa;
  async function ajustarValor(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selecionado || !previaServidor.data || !fechamento.isSuccess || fechamento.data) return;
    const form = event.currentTarget;
    const dados = new FormData(form);
    try {
      const texto = String(dados.get("valor_final"));
      const valor = texto ? centavos(texto).toString() : null;
      const justificativa = String(dados.get("justificativa")).trim();
      if (!justificativa) throw new Error("Informe a justificativa do ajuste.");
      const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(JSON.stringify(previaServidor.data)));
      const revisao = Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, "0")).join("");
      const payload = { funcionario_id: selecionado.id, pagamento, valor_final_centavos: valor, justificativa, revisao };
      const fingerprint = JSON.stringify(payload);
      if (tentativaAjuste.current?.dados !== fingerprint) tentativaAjuste.current = { dados: fingerprint, chave: crypto.randomUUID() };
      ajustar.mutate({ ...payload, idempotencia: tentativaAjuste.current.chave, codigo_mfa: String(dados.get("codigo_mfa")) }, { onSettled: () => { const campo = form.elements.namedItem("codigo_mfa"); if (campo instanceof HTMLInputElement) campo.value = ""; } });
    } catch (e) { setErroPagamento(e instanceof Error ? e.message : "Confira o ajuste."); }
  }
  async function imprimirIndividual() {
    if (!selecionado || !dataValida || imprimindoIndividual) return;
    setImprimindoIndividual(true);
    setErroPagamento("");
    try {
      const parametros = `funcionario_id=${encodeURIComponent(selecionado.id)}&pagamento=${encodeURIComponent(pagamento)}`;
      const fechado = await api<Previa | null>(`mock/folha/fechamentos?${parametros}`);
      const valores = fechado ?? await api<Previa>(`mock/folha/previa?${parametros}`);
      flushSync(() => setImpressaoIndividual({ nome: selecionado.nome, pagamento, valores, fechado: !!fechado }));
      document.body.classList.add("imprimindo-folha");
      const limpar = () => { document.body.classList.remove("imprimindo-folha"); setImpressaoIndividual(null); };
      window.addEventListener("afterprint", limpar, { once: true });
      try { window.print(); } catch (error) { limpar(); window.removeEventListener("afterprint", limpar); throw error; }
    } catch {
      setErroPagamento("Não foi possível atualizar o demonstrativo para impressão.");
    } finally {
      setImprimindoIndividual(false);
    }
  }
  function adicionar(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const dados = new FormData(form);
    const tipo = String(dados.get("tipo")) as LancamentoQuinzena["tipo"];
    const data = String(dados.get("data"));
    try {
      pagamentoDaQuinzena(data);
      const valorCentavos = tipo === "PRODUCAO" || tipo === "ADIANTAMENTO" ? centavos(String(dados.get("valor"))) : undefined;
      if (valorCentavos !== undefined && valorCentavos <= 0n) throw new Error("Informe valor maior que zero.");
      if (selecionado) {
        const payload = { funcionario_id: selecionado.id, tipo, data, valor_centavos: valorCentavos?.toString() ?? null };
        const fingerprint = JSON.stringify(payload);
        if (tentativaLancamento.current?.dados !== fingerprint) tentativaLancamento.current = { dados: fingerprint, chave: crypto.randomUUID() };
        criarRegistro.mutate({ ...payload, idempotencia: tentativaLancamento.current.chave }, { onSuccess: () => { tentativaLancamento.current = null; form.reset(); }, onError: (error) => setErro(error instanceof ApiError && error.status === 409 ? "Já existe uma falta ativa nesta data ou a solicitação entrou em conflito." : "Não foi possível salvar o lançamento fictício. Repita sem alterar os dados para recuperar a mesma solicitação.") });
      } else {
        if (tipo.startsWith("FALTA_") && lancamentos.some((item) => item.data === data && item.tipo.startsWith("FALTA_"))) throw new Error("Já existe uma falta nesta data.");
        setLancamentos((anteriores) => [...anteriores, { tipo, data, valorCentavos }]);
        form.reset();
      }
      setErro("");
    } catch (e) { setErro(e instanceof Error ? e.message : "Confira os dados."); }
  }
  function cadastrar(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const dados = new FormData(form);
    try {
      const nome = String(dados.get("nome")).trim();
      const valor = centavos(String(dados.get("salario")));
      if (!nome || valor <= 0n) throw new Error("Informe nome e salário fictícios válidos.");
      const payload = { nome, salario_centavos: valor.toString() };
      const fingerprint = JSON.stringify(payload);
      if (tentativaFuncionario.current?.dados !== fingerprint) tentativaFuncionario.current = { dados: fingerprint, chave: crypto.randomUUID() };
      criarFuncionario.mutate({ ...payload, idempotencia: tentativaFuncionario.current.chave }, { onSuccess: () => { tentativaFuncionario.current = null; form.reset(); setErro(""); }, onError: () => setErro("Não foi possível cadastrar. Repita sem alterar os dados para recuperar a mesma solicitação.") });
    } catch (e) { setErro(e instanceof Error ? e.message : "Confira os dados."); }
  }
  function editarNome(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selecionado) return;
    const form = event.currentTarget;
    const nome = String(new FormData(form).get("nome_editado")).trim();
    if (!nome || nome === selecionado.nome) { setErroEdicao("Informe um nome diferente para o funcionário."); return; }
    const payload = { id: selecionado.id, nome_anterior: selecionado.nome, nome };
    const dados = JSON.stringify(payload);
    if (tentativaEdicao.current?.dados !== dados) tentativaEdicao.current = { dados, chave: crypto.randomUUID() };
    editarFuncionario.mutate({ ...payload, idempotencia: tentativaEdicao.current.chave }, { onSuccess: () => { tentativaEdicao.current = null; form.reset(); setErroEdicao(""); }, onError: (error) => setErroEdicao(error instanceof ApiError && error.status === 409 ? "O cadastro foi alterado. Atualize e confira o nome antes de tentar novamente." : "Não foi possível editar. Repita sem alterar os dados para recuperar a solicitação.") });
  }
  function agendarSalario(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selecionado) return;
    const form = event.currentTarget;
    const dados = new FormData(form);
    try {
      const valor = centavos(String(dados.get("salario")));
      const vigente = String(dados.get("vigente"));
      if (valor <= 0n || pagamentoDaQuinzena(vigente) !== vigente) throw new Error("Informe salário positivo e uma data de pagamento no dia 05 ou 20.");
      const payload = { funcionario_id: selecionado.id, vigente_a_partir: vigente, salario_centavos: valor.toString() };
      const fingerprint = JSON.stringify(payload);
      if (tentativaSalario.current?.dados !== fingerprint) tentativaSalario.current = { dados: fingerprint, chave: crypto.randomUUID() };
      alterarSalario.mutate({ ...payload, idempotencia: tentativaSalario.current.chave }, { onSuccess: () => { tentativaSalario.current = null; form.reset(); setErro(""); }, onError: (error) => setErro(error instanceof ApiError && error.status === 409 ? "Use uma data futura sem alteração salarial cadastrada." : "Não foi possível salvar. Repita sem alterar os dados para recuperar a solicitação.") });
    } catch (e) { setErro(e instanceof Error ? e.message : "Confira os dados."); }
  }
  if (!user.roles.includes("ADMIN")) return <p role="alert">Somente administradores podem acessar a folha MOCK.</p>;
  const trabalhando = ajustar.isPending || editarFuncionario.isPending || criarRegistro.isPending || criarFuncionario.isPending || cancelarRegistro.isPending || alterarSalario.isPending || fechar.isPending || solicitarPagamento.isPending || aprovarPagamento.isPending || agendarPagamento.isPending || liquidarPagamento.isPending;
  const etapa = pagamentoFolha.data?.situacao === "LIQUIDADO_MOCK" ? 4 : pagamentoFolha.data?.situacao === "AGENDADO_MOCK" ? 3 : pagamentoFolha.data?.situacao === "APROVADO_MOCK" ? 2 : pagamentoFolha.data ? 1 : fechamento.data ? 0 : -1;
  const dataReferencia = pagamento || new Date().toISOString().slice(0, 10);
  const mesReferencia = dataReferencia.slice(0, 7);
  const quantidadeAtiva = selecionado ? registros.data?.filter((item) => !item.cancelado).length ?? 0 : lancamentos.length;
  const linhas = resultado ? [
    { titulo: "Salário da quinzena", valor: resultado.base, tipo: "base" },
    { titulo: "Produção extra", valor: resultado.producao, tipo: "positivo" },
    { titulo: "Faltas injustificadas", valor: resultado.faltas, tipo: "desconto" },
    { titulo: "Adiantamentos", valor: resultado.adiantamentos, tipo: "desconto" },
    ...("ajuste" in resultado && resultado.justificativa_ajuste ? [{ titulo: "Ajuste manual", valor: resultado.ajuste, tipo: "base" }] : []),
  ] : [];
  return <div className="folha-page">
    <div className="folha-heading">
      <div><div className="folha-eyebrow"><span className="folha-eyebrow-line" /> GESTÃO DE PESSOAS</div><h1>Folha de pagamento</h1><p>Acompanhe sua equipe e organize cada quinzena em um só lugar.</p></div>
      <div className="folha-demo-badge"><ShieldCheck size={16} aria-hidden="true" /> Ambiente demonstrativo <span>MOCK</span></div>
    </div>

    <FolhaRelatorio companyId={user.company_id} pagamento={pagamento} alterarData={(data) => { setPagamento(data); setErroPagamento(""); }} habilitado={dataValida && user.roles.includes("ADMIN")} bloqueado={trabalhando} selecionar={(id) => { setFuncionarioId(id); setErro(""); setErroEdicao(""); setErroPagamento(""); document.getElementById("folha-funcionario")?.scrollIntoView({ behavior: "smooth", block: "center" }); }} />
    <div className="folha-layout">
      <div className="folha-main">
        <section className="folha-card folha-employee">
          <div className="folha-section-header"><div className="folha-title"><span className="folha-icon folha-icon-blue"><UsersRound size={20} aria-hidden="true" /></span><div><h3>Funcionário</h3><p>Selecione quem você deseja acompanhar</p></div></div><span className="folha-count">{funcionarios.data?.length ?? 0} cadastrados</span></div>
          <div className="folha-employee-select"><span className="folha-avatar"><UserRound size={23} aria-hidden="true" /></span><div><label htmlFor="folha-funcionario">Funcionário</label><select id="folha-funcionario" value={funcionarioId} disabled={trabalhando} onChange={(event) => { setFuncionarioId(event.target.value); setErro(""); setErroEdicao(""); setErroPagamento(""); }}><option value="">Simulação temporária</option>{funcionarios.data?.map((item) => <option value={item.id} key={item.id}>{item.nome}</option>)}</select></div></div>
          {funcionarios.isError && <p role="alert" className="folha-alert">Não foi possível carregar os funcionários fictícios.</p>}{registros.isError && <p role="alert" className="folha-alert">Não foi possível carregar os lançamentos fictícios.</p>}{salarios.isError && <p role="alert" className="folha-alert">Não foi possível carregar o histórico salarial.</p>}
          {selecionado && <details className="folha-details"><summary>Editar nome do funcionário</summary>{erroEdicao && <p role="alert" className="folha-alert">{erroEdicao}</p>}<form className="folha-employee-form" onSubmit={editarNome}><label>Novo nome fictício<input name="nome_editado" defaultValue={selecionado.nome} key={selecionado.id} maxLength={120} required /></label><Button disabled={editarFuncionario.isPending}>Salvar nome</Button></form></details>}
          <details className="folha-details"><summary><Plus size={16} aria-hidden="true" /> Cadastrar funcionário fictício</summary><form className="folha-employee-form" onSubmit={cadastrar}><label>Nome fictício<input name="nome" maxLength={120} placeholder="Nome do funcionário" required /></label><label>Salário mensal fictício (R$)<input name="salario" inputMode="decimal" placeholder="0,00" required /></label><Button disabled={criarFuncionario.isPending}>Cadastrar funcionário fictício</Button></form></details>
        </section>

        <section className="folha-card folha-period-card">
          <div className="folha-section-header"><div className="folha-title"><span className="folha-icon folha-icon-orange"><CalendarDays size={20} aria-hidden="true" /></span><div><h3>Prévia de pagamento</h3><p>Selecione a data para visualizar os valores</p></div></div><span className="folha-status">{fechamento.data ? "Quinzena fechada" : "Prévia"}</span></div>
          <div className="folha-period-controls">{!selecionado && <label>Salário da simulação (R$)<input value={salario} onChange={(e) => setSalario(e.target.value)} inputMode="decimal" /></label>}<label>Data do pagamento<input type="date" disabled={trabalhando} value={pagamento} onChange={(e) => { setPagamento(e.target.value); setErroPagamento(""); }} /></label><div className="folha-quick-dates" aria-label="Escolher dia do pagamento"><span>Escolha rápida</span><div><button type="button" className={pagamento.endsWith("-05") ? "active" : ""} onClick={() => setPagamento(`${mesReferencia}-05`)} disabled={trabalhando}>Dia 05</button><button type="button" className={pagamento.endsWith("-20") ? "active" : ""} onClick={() => setPagamento(`${mesReferencia}-20`)} disabled={trabalhando}>Dia 20</button></div></div></div>
          {selecionado && (registros.isPending || salarios.isPending) && <p className="folha-hint">Carregando lançamentos e salários…</p>}{erroPrevia && <p role="alert" className="folha-alert">{erroPrevia}</p>}{selecionado && pagamento && !dataValida && <p role="alert" className="folha-alert">Informe uma data no dia 05 ou 20.</p>}{selecionado && dataValida && previaServidor.isFetching && <p className="folha-hint">Atualizando prévia…</p>}{selecionado && previaServidor.isError && <p role="alert" className="folha-alert">Não foi possível calcular a prévia.</p>}{selecionado && fechamento.isError && <p role="alert" className="folha-alert">Não foi possível consultar o fechamento.</p>}{erroPagamento && <p role="alert" className="folha-alert">{erroPagamento}</p>}
          {resultado ? <div className="folha-summary"><div className="folha-summary-lines">{linhas.map((linha) => <div key={linha.titulo}><span>{linha.titulo}</span><strong className={linha.tipo === "positivo" ? "folha-positive" : ""}>{brl(linha.valor.toString())}</strong></div>)}</div><div className="folha-total"><div><span>{fechamento.data ? "Total fechado" : "Total previsto"}</span><strong>{brl(resultado.total.toString())}</strong><small>{fechamento.data ? "Valores registrados para esta quinzena" : "Valor calculado para esta quinzena"}</small></div><span className="folha-total-icon"><WalletCards size={23} aria-hidden="true" /></span></div></div> : <div className="folha-empty"><CalendarDays size={23} aria-hidden="true" /><strong>Escolha uma data de pagamento</strong><span>Os valores da quinzena vão aparecer aqui.</span></div>}
          <div className="folha-period-note"><Clock3 size={16} aria-hidden="true" /><span>O salário é dividido entre os dias 05 e 20. O centavo restante fica no dia 05.</span></div>
          {selecionado && fechamento.data && <p className="folha-closed"><LockKeyhole size={16} aria-hidden="true" /> Quinzena fechada em MOCK. Não representa aprovação nem pagamento.</p>}
          {selecionado && resultado && "justificativa_ajuste" in resultado && resultado.justificativa_ajuste && <p>Valor calculado: {brl((BigInt(resultado.total) - BigInt(resultado.ajuste)).toString())}. Justificativa do ajuste: {resultado.justificativa_ajuste}</p>}
          {selecionado && dataValida && fechamento.isSuccess && !fechamento.data && <details className="folha-details"><summary>Ajustar valor final fictício</summary><p>Informe o valor final ou deixe em branco para voltar ao cálculo automático.</p><form className="folha-employee-form" onSubmit={(event) => void ajustarValor(event)}><label>Valor final (R$)<input name="valor_final" inputMode="decimal" placeholder="0,00" /></label><label>Justificativa<input name="justificativa" maxLength={500} required /></label><label>Código MFA para ajuste<input name="codigo_mfa" inputMode="numeric" autoComplete="one-time-code" required /></label><Button disabled={trabalhando || previaServidor.isFetching || !previaServidor.isSuccess}>Salvar ajuste fictício</Button></form></details>}
          {selecionado && dataValida && <Button variant="outline" disabled={imprimindoIndividual || trabalhando} onClick={imprimirIndividual}>Imprimir demonstrativo individual</Button>}
          {selecionado && dataValida && fechamento.isSuccess && !fechamento.data && <div className="folha-close-row"><p>Após fechar, esta quinzena não poderá receber novos lançamentos ou cancelamentos.</p><Button disabled={fechar.isPending || !previaServidor.isSuccess || previaServidor.isFetching} onClick={() => { const dados = `${funcionarioId}:${pagamento}`; if (tentativaFechamento.current?.dados !== dados) tentativaFechamento.current = { dados, chave: crypto.randomUUID() }; fechar.mutate({ funcionario_id: funcionarioId, pagamento, idempotencia: tentativaFechamento.current.chave }); }}>Fechar quinzena fictícia</Button></div>}
        </section>

        <section className="folha-card folha-entries">
          <div className="folha-section-header"><div className="folha-title"><span className="folha-icon folha-icon-blue"><FileText size={20} aria-hidden="true" /></span><div><h3>Lançamento fictício</h3><p>Registre faltas, adiantamentos e produção extra</p></div></div><span className="folha-count">{quantidadeAtiva} {quantidadeAtiva === 1 ? "registro" : "registros"}</span></div>
          <form className="folha-entry-form" onSubmit={adicionar}><label>Tipo<select name="tipo"><option value="FALTA_INJUSTIFICADA">Falta injustificada</option><option value="FALTA_JUSTIFICADA">Falta justificada</option><option value="ADIANTAMENTO">Adiantamento</option><option value="PRODUCAO">Produção extra</option></select></label><label>Data<input name="data" type="date" required /></label><label>Valor em reais para produção ou adiantamento<input name="valor" inputMode="decimal" placeholder="0,00" /></label><Button disabled={criarRegistro.isPending}><Plus size={17} aria-hidden="true" /> {selecionado ? "Salvar lançamento fictício" : "Adicionar à simulação"}</Button></form>
          {erro && <p role="alert" className="folha-alert">{erro}</p>}
          <div className="folha-history-title"><strong>Histórico de lançamentos</strong><span>{selecionado ? "Registros do funcionário" : "Nesta simulação"}</span></div>
          {selecionado ? (registros.data?.length ? <ul className="folha-list">{registros.data.map((item) => <li key={item.id}><span className="folha-list-icon"><FileText size={17} aria-hidden="true" /></span><div className="folha-list-main"><strong>{item.tipo.replaceAll("_", " ")}</strong><small>{item.data} · pagamento {pagamentoDaQuinzena(item.data)}</small></div><div className="folha-list-end">{item.valor_centavos !== null && <strong>{brl(item.valor_centavos)}</strong>}{item.cancelado ? <span className="folha-cancelled">Cancelado</span> : <Button variant="outline" disabled={cancelarRegistro.isPending} onClick={() => { const chave = tentativasCancelamento.current.get(item.id) ?? crypto.randomUUID(); tentativasCancelamento.current.set(item.id, chave); cancelarRegistro.mutate({ id: item.id, chave }); }}>Cancelar lançamento</Button>}</div></li>)}</ul> : <div className="folha-history-empty">Nenhum lançamento registrado para este funcionário.</div>) : valores.length > 0 ? <ul className="folha-list">{valores.map((item, index) => <li key={index}><span className="folha-list-icon"><FileText size={17} aria-hidden="true" /></span><div className="folha-list-main"><strong>{item.tipo.replaceAll("_", " ")}</strong><small>{item.data} · pagamento {pagamentoDaQuinzena(item.data)}</small></div><div className="folha-list-end">{item.valorCentavos !== undefined && <strong>{brl(item.valorCentavos.toString())}</strong>}<Button variant="outline" onClick={() => setLancamentos((rows) => rows.filter((_, i) => i !== index))}>Remover</Button></div></li>)}</ul> : <div className="folha-history-empty">Adicione um lançamento para começar a simulação.</div>}
        </section>
      </div>

      <div className="folha-side">
        <section className="folha-card folha-profile"><div className="folha-side-label">FUNCIONÁRIO SELECIONADO</div><div className="folha-profile-person"><span className="folha-profile-avatar"><UserRound size={28} aria-hidden="true" /></span><div><h3>{selecionado?.nome ?? "Simulação temporária"}</h3><p>{selecionado ? "Cadastro fictício" : "Sem funcionário vinculado"}</p></div></div><div className="folha-profile-divider" /><div className="folha-profile-row"><span>Salário mensal</span><strong>{selecionado ? brl(salarioNaData(selecionado.salario_centavos, pagamento || new Date().toISOString().slice(0, 10), salarios.data ?? []).toString()) : (() => { try { return brl(centavos(salario).toString()); } catch { return "—"; } })()}</strong></div><div className="folha-profile-row"><span>Registros ativos</span><strong>{quantidadeAtiva}</strong></div></section>
        {selecionado && <section className="folha-card folha-salary"><div className="folha-title"><span className="folha-icon folha-icon-orange"><CircleDollarSign size={20} aria-hidden="true" /></span><div><h3>Histórico salarial fictício</h3><p>Alterações para pagamentos futuros</p></div></div><p className="folha-salary-initial">Salário inicial <strong>{brl(selecionado.salario_centavos)}</strong></p><form onSubmit={agendarSalario}><label>Novo salário (R$)<input name="salario" inputMode="decimal" placeholder="0,00" required /></label><label>Pagamento a partir de<input name="vigente" type="date" required /></label><Button variant="outline" disabled={alterarSalario.isPending}>Agendar salário fictício</Button></form>{!!salarios.data?.length && <ul className="folha-salary-list">{salarios.data.map((item) => <li key={item.vigente_a_partir}><span>{item.vigente_a_partir}</span><strong>{brl(item.salario_centavos)}</strong></li>)}</ul>}</section>}
        {selecionado && <FolhaDocumentos key={selecionado.id} companyId={user.company_id} empresa={user.company} funcionarioId={selecionado.id} nome={selecionado.nome} pagamento={pagamento} fechado={!!fechamento.data} />}
        <section className="folha-card folha-flow"><div className="folha-title"><span className="folha-icon folha-icon-orange"><WalletCards size={20} aria-hidden="true" /></span><div><h3>Pagamento fictício da folha</h3><p>Acompanhe cada etapa do processo</p></div></div><ol className="folha-steps">{["Quinzena fechada", "Solicitação criada", "Aprovação", "Agendamento", "Liquidação simulada"].map((titulo, index) => <li key={titulo} className={etapa >= index ? "done" : ""}><span>{etapa >= index ? <Check size={14} aria-hidden="true" /> : index + 1}</span><div><strong>{titulo}</strong><small>{etapa >= index ? "Concluído em MOCK" : "Aguardando"}</small></div></li>)}</ol>
          {!selecionado || !fechamento.data ? <div className="folha-flow-note">Feche a quinzena de um funcionário para iniciar o pagamento fictício.</div> : <><p className="folha-flow-note">Demonstração: não há envio nem agendamento bancário e o resultado não representa crédito bancário. O limite é R$ 100.000,00.</p>{pagamentoFolha.isError && <p role="alert" className="folha-alert">Não foi possível consultar a solicitação.</p>}{pagamentoFolha.isSuccess && !pagamentoFolha.data && <Button disabled={solicitarPagamento.isPending} onClick={() => { const dados = `${funcionarioId}:${pagamento}`; if (tentativaPagamento.current?.dados !== dados) tentativaPagamento.current = { dados, chave: crypto.randomUUID() }; solicitarPagamento.mutate({ funcionario_id: funcionarioId, pagamento, idempotencia: tentativaPagamento.current.chave }); }}>Preparar pagamento fictício</Button>}{pagamentoFolha.isFetching && <p className="folha-hint">Atualizando pagamento fictício…</p>}{pagamentoFolha.isSuccess && !pagamentoFolha.isFetching && pagamentoFolha.data && <><div className="folha-payment-info"><span>Chave fictícia</span><strong>{pagamentoFolha.data.chave_ficticia}</strong><span>Valor</span><strong>{brl(pagamentoFolha.data.valor_centavos)}</strong><span className="folha-payment-status">{pagamentoFolha.data.situacao === "LIQUIDADO_MOCK" ? "Liquidação simulada" : pagamentoFolha.data.situacao === "AGENDADO_MOCK" ? "Agendado em MOCK" : pagamentoFolha.data.situacao === "APROVADO_MOCK" ? "Aprovado em MOCK" : "Aguardando aprovação"}</span></div>{pagamentoFolha.data.pode_aprovar && <form className="folha-mfa" onSubmit={(event) => { event.preventDefault(); const item = pagamentoFolha.data; if (!item) return; const form = event.currentTarget; const codigo = String(new FormData(form).get("codigo")); if (tentativaAprovacao.current?.id !== item.id) tentativaAprovacao.current = { id: item.id, chave: crypto.randomUUID() }; aprovarPagamento.mutate({ id: item.id, funcionario_id: item.funcionario_id, pagamento: item.pagamento, valor_centavos: item.valor_centavos, chave_idempotencia: tentativaAprovacao.current.chave, codigo_mfa: codigo }, { onSettled: () => form.reset() }); }}><label>Código MFA<input name="codigo" inputMode="numeric" autoComplete="one-time-code" required /></label><Button disabled={aprovarPagamento.isPending}>Aprovar pagamento fictício</Button></form>}{pagamentoFolha.data.pode_agendar && <form className="folha-mfa" onSubmit={(event) => { event.preventDefault(); const item = pagamentoFolha.data; if (!item) return; const form = event.currentTarget; const codigo = String(new FormData(form).get("codigo")); if (tentativaAgendamento.current?.id !== item.id) tentativaAgendamento.current = { id: item.id, chave: crypto.randomUUID() }; agendarPagamento.mutate({ id: item.id, funcionario_id: item.funcionario_id, pagamento: item.pagamento, valor_centavos: item.valor_centavos, chave_idempotencia: tentativaAgendamento.current.chave, codigo_mfa: codigo }, { onSettled: () => form.reset() }); }}><label>Código MFA para agendamento<input name="codigo" inputMode="numeric" autoComplete="one-time-code" required /></label><Button disabled={agendarPagamento.isPending}>Agendar ficticiamente</Button></form>}{pagamentoFolha.data.pode_simular_liquidacao && <form className="folha-mfa" onSubmit={(event) => { event.preventDefault(); const item = pagamentoFolha.data; if (!item) return; const form = event.currentTarget; const codigo = String(new FormData(form).get("codigo")); if (tentativaLiquidacao.current?.id !== item.id) tentativaLiquidacao.current = { id: item.id, chave: crypto.randomUUID() }; liquidarPagamento.mutate({ id: item.id, funcionario_id: item.funcionario_id, pagamento: item.pagamento, valor_centavos: item.valor_centavos, chave_idempotencia: tentativaLiquidacao.current.chave, codigo_mfa: codigo }, { onSettled: () => form.reset() }); }}><p>A simulação pode ocorrer em qualquer data e não representa crédito bancário.</p><label>Código MFA para simulação<input name="codigo" inputMode="numeric" autoComplete="one-time-code" required /></label><Button disabled={liquidarPagamento.isPending}>Simular liquidação</Button></form>}</>}</>}
        </section>
        <div className="folha-security-note"><ShieldCheck size={18} aria-hidden="true" /><p><strong>Ambiente de demonstração</strong><br />Use apenas dados fictícios. Nenhum pagamento é enviado.</p></div>
      </div>
    </div>
    {impressaoIndividual && <section className="folha-print-area" aria-hidden="true"><h1>Demonstrativo individual — MOCK</h1><p>Funcionário fictício: {impressaoIndividual.nome}</p><p>Pagamento: {impressaoIndividual.pagamento.split("-").reverse().join("/")}</p><p>Período dos lançamentos: {periodo(impressaoIndividual.pagamento)}</p><p>Situação: {impressaoIndividual.fechado ? "Quinzena fechada em MOCK" : "Prévia"}</p><table><tbody>{[["Salário da quinzena", impressaoIndividual.valores.base], ["Produção extra", impressaoIndividual.valores.producao], ["Desconto de faltas", impressaoIndividual.valores.faltas], ["Adiantamentos", impressaoIndividual.valores.adiantamentos], ["Valor calculado", (BigInt(impressaoIndividual.valores.total) - BigInt(impressaoIndividual.valores.ajuste)).toString()], ["Ajuste manual", impressaoIndividual.valores.ajuste], ["Total", impressaoIndividual.valores.total]].map(([titulo, valor]) => <tr key={titulo}><th>{titulo}</th><td>{brl(valor)}</td></tr>)}</tbody></table>{impressaoIndividual.valores.justificativa_ajuste && <p>Justificativa do ajuste: {impressaoIndividual.valores.justificativa_ajuste}</p>}<p>Dados fictícios. Este documento não comprova pagamento.</p><p style={{ marginTop: "25mm" }}>________________________________________<br />Assinatura do funcionário</p></section>}
  </div>;
}
