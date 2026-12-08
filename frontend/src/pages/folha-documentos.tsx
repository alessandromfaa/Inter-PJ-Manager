import { useRef, useState, type FormEvent } from "react";
import { flushSync } from "react-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button } from "../components/button";
import { Recibo13 } from "./recibo-13";
import { api, brl } from "../services/api";

type Documento = { id: string; funcionario_id: string; tipo: "DECIMO_TERCEIRO" | "COMPLEMENTAR"; ano: number | null; parcela: number | null; data: string; pagamento: string | null; valor_centavos: string; descricao: string; finalizado: boolean; cancelado: boolean; motivo_cancelamento: string | null; nome_funcionario: string; nome_empresa: string };
type Entrada = Omit<Documento, "id" | "finalizado" | "cancelado" | "motivo_cancelamento" | "nome_funcionario" | "nome_empresa"> & { idempotencia: string; codigo_mfa: string };
const dataBr = (value: string) => value.split("-").reverse().join("/");
function valorEmCentavos(value: string): string {
  if (!/^-?\d+(,\d{1,2})?$/.test(value)) throw new Error("Informe um valor como 1500,00 ou -50,00.");
  const negativo = value.startsWith("-");
  const [inteiro, decimal = ""] = value.replace(/^-/, "").split(",");
  return ((BigInt(inteiro) * 100n + BigInt(decimal.padEnd(2, "0"))) * (negativo ? -1n : 1n)).toString();
}

export function FolhaDocumentos({ companyId, empresa, funcionarioId, nome, pagamento, fechado }: { companyId: string; empresa: string; funcionarioId: string; nome: string; pagamento: string; fechado: boolean }) {
  const cache = useQueryClient();
  const [erro, setErro] = useState("");
  const [tipo, setTipo] = useState<Documento["tipo"]>("DECIMO_TERCEIRO");
  const [impressao, setImpressao] = useState<Documento | null>(null);
  const tentativa = useRef<{ dados: string; chave: string } | null>(null);
  const tentativaCancelamento = useRef<{ dados: string; chave: string } | null>(null);
  const tentativaFinal = useRef<{ id: string; chave: string } | null>(null);
  const documentos = useQuery({ queryKey: ["folha-documentos", companyId, funcionarioId], queryFn: () => api<Documento[]>(`mock/folha/documentos?funcionario_id=${encodeURIComponent(funcionarioId)}`) });
  const criar = useMutation({ mutationFn: (entrada: Entrada) => api<Documento>("mock/folha/documentos", entrada), onSuccess: async () => { tentativa.current = null; setErro(""); await cache.invalidateQueries({ queryKey: ["folha-documentos", companyId, funcionarioId] }); }, onError: () => setErro("Não foi possível criar o documento. Confira os dados e o MFA; o 13º aceita um registro por parcela e ano.") });
  const finalizar = useMutation({ mutationFn: ({ id, ...entrada }: { id: string; idempotencia: string; codigo_mfa: string }) => api<Documento>(`mock/folha/documentos/${id}/finalizar`, entrada), onSuccess: async () => { tentativaFinal.current = null; setErro(""); await cache.invalidateQueries({ queryKey: ["folha-documentos", companyId, funcionarioId] }); }, onError: () => setErro("Não foi possível finalizar. Confira o MFA e tente novamente.") });
  const cancelar = useMutation({ mutationFn: ({ id, ...entrada }: { id: string; idempotencia: string; codigo_mfa: string; motivo: string }) => api<Documento>(`mock/folha/documentos/${id}/cancelar`, entrada), onSuccess: async () => { tentativaCancelamento.current = null; setErro(""); await cache.invalidateQueries({ queryKey: ["folha-documentos", companyId, funcionarioId] }); }, onError: () => setErro("Não foi possível cancelar. Somente o autor pode cancelar rascunhos com MFA.") });
  function criarDocumento(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const dados = new FormData(form);
    try {
      const payload = { funcionario_id: funcionarioId, tipo, ano: tipo === "DECIMO_TERCEIRO" ? Number(dados.get("ano")) : null, parcela: tipo === "DECIMO_TERCEIRO" ? Number(dados.get("parcela")) : null, data: String(dados.get("data")), pagamento: tipo === "COMPLEMENTAR" ? pagamento : null, valor_centavos: valorEmCentavos(String(dados.get("valor"))), descricao: String(dados.get("descricao")).trim() };
      const fingerprint = JSON.stringify(payload);
      if (tentativa.current?.dados !== fingerprint) tentativa.current = { dados: fingerprint, chave: crypto.randomUUID() };
      criar.mutate({ ...payload, idempotencia: tentativa.current.chave, codigo_mfa: String(dados.get("codigo_mfa")) }, { onSettled: () => { const campo = form.elements.namedItem("codigo_mfa"); if (campo instanceof HTMLInputElement) campo.value = ""; } });
    } catch (e) { setErro(e instanceof Error ? e.message : "Confira os dados."); }
  }
  function imprimir(doc: Documento) {
    flushSync(() => setImpressao(doc));
    document.body.classList.add("imprimindo-documento-folha");
    const limpar = () => { document.body.classList.remove("imprimindo-documento-folha"); setImpressao(null); };
    window.addEventListener("afterprint", limpar, { once: true });
    try { window.print(); } catch { limpar(); window.removeEventListener("afterprint", limpar); setErro("Não foi possível imprimir o documento."); }
  }
  return <section className="folha-card folha-salary"><Recibo13 nome={nome} empresa={empresa} simulacao />
    <details className="folha-details"><summary>Documentos anteriores e complementares</summary><h3>Documentos fictícios</h3><p>Outra pessoa administradora deve finalizar cada documento com MFA. Documentos não representam pagamento bancário. Para corrigir um rascunho, o autor deve cancelá-lo e criar outro.</p>
    <form onSubmit={criarDocumento}><label>Tipo<select value={tipo} onChange={(e) => setTipo(e.target.value as Documento["tipo"])}><option value="DECIMO_TERCEIRO">Recibo de 13º</option><option value="COMPLEMENTAR">Documento complementar</option></select></label>
      {tipo === "DECIMO_TERCEIRO" ? <><label>Ano de referência<input name="ano" type="number" min="1900" max="9999" defaultValue={new Date().getFullYear()} required /></label><label>Parcela<select name="parcela"><option value="1">1ª parcela</option><option value="2">2ª parcela</option></select></label></> : <p>{fechado ? `Quinzena fechada: ${dataBr(pagamento)}. O valor pode ser positivo ou negativo.` : "Selecione uma quinzena fechada para criar o documento complementar."}</p>}
      <label>Data do documento<input name="data" type="date" required /></label><label>Valor fictício (R$)<input name="valor" inputMode="decimal" required /></label><label>Descrição ou justificativa<input name="descricao" maxLength={500} required /></label><label>Código MFA do documento<input name="codigo_mfa" inputMode="numeric" autoComplete="one-time-code" required /></label><Button disabled={criar.isPending || (tipo === "COMPLEMENTAR" && !fechado)}>Criar rascunho fictício</Button>
    </form>
    {erro && <p role="alert" className="folha-alert">{erro}</p>}{documentos.isError && <p role="alert">Não foi possível consultar os documentos.</p>}
    <ul className="folha-salary-list">{documentos.data?.map((doc) => <li key={doc.id}><div><strong>{doc.tipo === "DECIMO_TERCEIRO" ? `13º ${doc.ano} · ${doc.parcela}ª parcela` : `Complementar · ${dataBr(doc.pagamento!)}`}</strong><p>{brl(doc.valor_centavos)} · {doc.cancelado ? "Cancelado" : doc.finalizado ? "Finalizado" : "Rascunho"}</p><p>{doc.descricao}</p>{doc.cancelado ? <p>Motivo do cancelamento: {doc.motivo_cancelamento}</p> : doc.finalizado ? <Button variant="outline" onClick={() => imprimir(doc)}>Imprimir documento</Button> : <form onSubmit={(event) => { event.preventDefault(); const form = event.currentTarget; const codigo = String(new FormData(form).get("codigo")); if (tentativaFinal.current?.id !== doc.id) tentativaFinal.current = { id: doc.id, chave: crypto.randomUUID() }; finalizar.mutate({ id: doc.id, idempotencia: tentativaFinal.current.chave, codigo_mfa: codigo }, { onSettled: () => form.reset() }); }}><label>Código MFA para finalizar<input name="codigo" inputMode="numeric" autoComplete="one-time-code" required /></label><Button disabled={finalizar.isPending}>Finalizar documento fictício</Button></form>}{!doc.finalizado && !doc.cancelado && <form onSubmit={(event) => { event.preventDefault(); const form = event.currentTarget; const dados = new FormData(form); const payload = { id: doc.id, motivo: String(dados.get("motivo")).trim() }; const fingerprint = JSON.stringify(payload); if (tentativaCancelamento.current?.dados !== fingerprint) tentativaCancelamento.current = { dados: fingerprint, chave: crypto.randomUUID() }; cancelar.mutate({ ...payload, idempotencia: tentativaCancelamento.current.chave, codigo_mfa: String(dados.get("codigo")) }, { onSettled: () => { const campo = form.elements.namedItem("codigo"); if (campo instanceof HTMLInputElement) campo.value = ""; } }); }}><label>Motivo do cancelamento<input name="motivo" maxLength={500} required /></label><label>Código MFA para cancelar<input name="codigo" inputMode="numeric" autoComplete="one-time-code" required /></label><Button variant="outline" disabled={cancelar.isPending}>Cancelar rascunho</Button></form>}</div></li>)}</ul>
    {impressao && <section className="folha-document-print" aria-hidden="true"><h1>{impressao.tipo === "DECIMO_TERCEIRO" ? "Recibo de 13º" : "Documento complementar de folha"} — MOCK</h1><p>Empresa fictícia: {impressao.nome_empresa}</p><p>Funcionário fictício: {impressao.nome_funcionario}</p><p>Data: {dataBr(impressao.data)}</p><p>{impressao.tipo === "DECIMO_TERCEIRO" ? `Referência: ${impressao.ano} · ${impressao.parcela}ª parcela` : `Quinzena fechada: ${dataBr(impressao.pagamento!)}`}</p><p>Valor: {brl(impressao.valor_centavos)}</p><p>Descrição: {impressao.descricao}</p><p>Documento fictício. Não comprova pagamento nem altera solicitações existentes.</p><p style={{ marginTop: "25mm" }}>________________________________________<br />Assinatura do funcionário</p></section>}
    </details></section>;
}
