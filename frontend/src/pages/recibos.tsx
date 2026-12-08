import { useRef, useState, type FormEvent } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, ApiError, type Identity } from "../services/api";
import { Button } from "../components/button";
import { MfaPanel } from "./mock-payments";
import { Recibo13 } from "./recibo-13";

type Funcionario = { id: string; nome: string };
type Solicitacao = { id: string; funcionario_id: string; nome_anterior: string | null; nome: string; pode_aprovar: boolean };
type Sugestao = { funcionario_id: string; nome_atual: string; nome_sugerido: string };
type Pedido = { funcionario_id: string | null; nome_anterior: string | null; nome: string; idempotencia: string; codigo_mfa: string };

export function Recibos({ user, onExpired }: { user: Identity; onExpired: () => void }) {
  const [id, setId] = useState("");
  const [editId, setEditId] = useState("");
  const [nome, setNome] = useState("");
  const [codigo, setCodigo] = useState("");
  const [mensagem, setMensagem] = useState("");
  const pedidoRef = useRef<{ dados: string; chave: string } | null>(null);
  const aprovacaoRef = useRef<Record<string, string>>({});
  const cache = useQueryClient();
  const queryKey = ["recibo-funcionarios", user.company_id];
  const pendentesKey = ["recibo-solicitacoes", user.company_id];
  const admin = user.roles.includes("ADMIN");
  const editor = user.roles.includes("RECEIPT_EDITOR") && !admin;
  const podeAcessar = admin || editor;
  const funcionarios = useQuery({ queryKey, queryFn: () => api<Funcionario[]>("recibos/funcionarios"), enabled: podeAcessar });
  const pendentes = useQuery({ queryKey: pendentesKey, queryFn: () => api<Solicitacao[]>("recibos/funcionarios/solicitacoes"), enabled: podeAcessar });
  const sugestoes = useQuery({ queryKey: ["recibo-sugestoes", user.company_id], queryFn: () => api<Sugestao[]>("recibos/funcionarios/sugestoes"), enabled: podeAcessar });
  const atualizar = async () => { await Promise.all([cache.invalidateQueries({ queryKey }), cache.invalidateQueries({ queryKey: pendentesKey }), cache.invalidateQueries({ queryKey: ["recibo-sugestoes", user.company_id] })]); };
  const solicitar = useMutation({ mutationFn: (p: Pedido) => api<Solicitacao>("recibos/funcionarios/solicitacoes", p), onSuccess: async () => { pedidoRef.current = null; setCodigo(""); setNome(""); setEditId(""); setMensagem("Solicitação criada. Outro administrador deve aprová-la."); await atualizar(); }, onError: (e) => { setCodigo(""); setMensagem(e instanceof ApiError && e.status === 409 ? "Os dados mudaram ou a solicitação conflita com outra. Atualize a lista." : "Não foi possível solicitar. Confira o autenticador e tente novamente."); } });
  const aprovar = useMutation({ mutationFn: (p: { id: string; idempotencia: string; codigo_mfa: string }) => api<Funcionario>(`recibos/funcionarios/solicitacoes/${p.id}/aprovar`, { idempotencia: p.idempotencia, codigo_mfa: p.codigo_mfa }), onSuccess: async (_, p) => { delete aprovacaoRef.current[p.id]; setMensagem("Alteração aprovada e cadastro atualizado."); await atualizar(); }, onError: (e) => setMensagem(e instanceof ApiError && e.status === 409 ? "O cadastro mudou ou já existe esse nome. Confira antes de aprovar." : "Não foi possível aprovar. Confira o autenticador e tente novamente.") });
  const selecionado = funcionarios.data?.find((item) => item.id === id);
  const sugestaoSelecionada = sugestoes.data?.find((item) => item.funcionario_id === id);
  const nomeSelecionado = sugestaoSelecionada?.nome_sugerido ?? selecionado?.nome;
  const editado = funcionarios.data?.find((item) => item.id === editId);
  if (!podeAcessar) return <p role="alert">Seu perfil não permite acessar os recibos.</p>;
  function enviar(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (editId && !editado) return;
    const dados = { funcionario_id: editado?.id ?? null, nome_anterior: editado?.nome ?? null, nome: nome.trim() };
    const fingerprint = JSON.stringify(dados);
    if (pedidoRef.current?.dados !== fingerprint) pedidoRef.current = { dados: fingerprint, chave: crypto.randomUUID() };
    solicitar.mutate({ ...dados, idempotencia: pedidoRef.current.chave, codigo_mfa: codigo });
  }
  return <div className="folha-page">
    <section className="folha-card folha-salary"><h2>Recibo de 13º</h2><label>Funcionário<select value={id} onChange={(event) => setId(event.target.value)}><option value="">Selecione um funcionário</option>{funcionarios.data?.map((item) => { const sugestao = sugestoes.data?.find((s) => s.funcionario_id === item.id); return <option key={item.id} value={item.id}>{sugestao ? `${sugestao.nome_sugerido} (nome do extrato; confira)` : item.nome}</option>; })}</select></label>{funcionarios.isPending && <p>Carregando funcionários…</p>}{funcionarios.isError && <p role="alert">Não foi possível carregar os funcionários.</p>}{sugestoes.isPending && <p>Conferindo nomes disponíveis no extrato…</p>}{sugestoes.isError && <p role="alert">Não foi possível conferir nomes no extrato; são exibidos os nomes já cadastrados.</p>}{funcionarios.data?.length === 0 && <p>Não há funcionários ativos cadastrados para recibos.</p>}{sugestaoSelecionada && <p>Nome encontrado no extrato. Confira se pertence ao funcionário antes de emitir; o cadastro continua como {sugestaoSelecionada.nome_atual}.</p>}{selecionado && nomeSelecionado && !sugestoes.isPending && <Recibo13 key={selecionado.id} nome={nomeSelecionado} empresa={user.company} simulacao={false} />}</section>
    <details className="folha-card folha-details"><summary>Cadastro e edição de funcionários</summary>
      <p>O responsável pelo cadastro solicita alterações; o administrador designado confere e aprova com autenticador.</p>
      {editor && sugestoes.data && sugestoes.data.length > 0 && <div><h3>Nomes encontrados no extrato</h3><p>Confira se cada Pix pertence ao funcionário antes de usar a sugestão.</p><ul className="folha-salary-list">{sugestoes.data.map((item) => <li key={item.funcionario_id}><div><strong>{item.nome_atual}</strong><p>Sugestão: {item.nome_sugerido}</p><Button type="button" variant="outline" onClick={() => { setEditId(item.funcionario_id); setNome(item.nome_sugerido); setMensagem("Confira o nome e informe seu código para solicitar a correção."); }}>Usar sugestão</Button></div></li>)}</ul></div>}
      {editor && <form className="folha-employee-form" onSubmit={enviar}>
        <label>Funcionário para editar<select value={editId} onChange={(event) => { const value = event.target.value; setEditId(value); setNome(funcionarios.data?.find((item) => item.id === value)?.nome ?? ""); setMensagem(""); }}><option value="">Novo funcionário</option>{funcionarios.data?.map((item) => <option key={item.id} value={item.id}>{item.nome}</option>)}</select></label>
        <label>Nome completo<input value={nome} onChange={(event) => setNome(event.target.value)} maxLength={120} required /></label>
        <label>Código para solicitar<input value={codigo} onChange={(event) => setCodigo(event.target.value)} inputMode="numeric" autoComplete="one-time-code" pattern="[0-9]{6}" required /></label>
        <Button disabled={solicitar.isPending || funcionarios.isError}>Solicitar {editId ? "correção" : "cadastro"}</Button>
      </form>}
      {mensagem && <p role="status">{mensagem}</p>}
      <h3>Solicitações pendentes</h3>{pendentes.isError && <p role="alert">Não foi possível carregar as solicitações.</p>}{pendentes.data?.length === 0 && <p>Não há solicitações pendentes.</p>}
      <ul className="folha-salary-list">{pendentes.data?.map((item) => <li key={item.id}><div><strong>{item.nome}</strong><p>{item.nome_anterior ? `Correção de: ${item.nome_anterior}` : "Novo funcionário"}</p>{item.pode_aprovar ? <form onSubmit={(event) => { event.preventDefault(); const form = event.currentTarget; const codigo_mfa = String(new FormData(form).get("codigo")); aprovacaoRef.current[item.id] ??= crypto.randomUUID(); aprovar.mutate({ id: item.id, idempotencia: aprovacaoRef.current[item.id], codigo_mfa }, { onSettled: () => form.reset() }); }}><label>Código para aprovar<input name="codigo" inputMode="numeric" autoComplete="one-time-code" pattern="[0-9]{6}" required /></label><Button disabled={aprovar.isPending}>Aprovar alteração</Button></form> : <p>Aguardando aprovação de outro administrador.</p>}</div></li>)}</ul>
      <MfaPanel user={user} onExpired={onExpired} />
    </details>
  </div>;
}
