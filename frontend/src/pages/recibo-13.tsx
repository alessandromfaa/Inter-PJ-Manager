import { useState, type FormEvent } from "react";
import { flushSync } from "react-dom";
import { Button } from "../components/button";
import { brl } from "../services/api";

export function Recibo13({ nome, empresa, simulacao }: { nome: string; empresa: string; simulacao: boolean }) {
  const [recibo, setRecibo] = useState<{ nome: string; empresa: string; valor: string; data: string; ano: number } | null>(null);
  const [erro, setErro] = useState("");
  function emitir(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    try {
      const entrada = String(new FormData(event.currentTarget).get("valor_13"));
      if (!/^\d+(,\d{1,2})?$/.test(entrada)) throw new Error("Informe valores como 1500,00.");
      const [inteiro, decimal = ""] = entrada.split(",");
      const valor = BigInt(inteiro) * 100n + BigInt(decimal.padEnd(2, "0"));
      if (valor <= 0n || valor > 999_999_999_999n) throw new Error("Informe um valor positivo válido.");
      const agora = new Date();
      flushSync(() => setRecibo({ nome, empresa, valor: valor.toString(), data: agora.toLocaleDateString("pt-BR", { day: "numeric", month: "long", year: "numeric" }), ano: agora.getFullYear() }));
      setErro("");
      document.body.classList.add("imprimindo-documento-folha");
      const limpar = () => { document.body.classList.remove("imprimindo-documento-folha"); setRecibo(null); };
      window.addEventListener("afterprint", limpar, { once: true });
      try { window.print(); } catch { limpar(); window.removeEventListener("afterprint", limpar); throw new Error("Não foi possível abrir a impressão."); }
    } catch (e) { setErro(e instanceof Error ? e.message : "Confira o valor."); }
  }
  return <><h3>Emitir recibo de 13º</h3><p>Funcionário: <strong>{nome}</strong></p><form onSubmit={emitir}><label>Valor do 13º (R$)<input name="valor_13" inputMode="decimal" placeholder="0,00" required /></label><Button>Emitir documento</Button></form><p>O documento abre para impressão ou PDF e não fica salvo no sistema.</p>{erro && <p role="alert" className="folha-alert">{erro}</p>}
    {recibo && <section className="folha-document-print recibo-13-simples" aria-hidden="true"><h1>RECIBO · {brl(recibo.valor)}</h1><p className="recibo-13-texto">Documento referente ao 13º salário de {recibo.ano}, emitido por {recibo.empresa} para {recibo.nome}, no valor de {brl(recibo.valor)}.</p><p className="recibo-13-data">Emitido em {recibo.data}.</p><div className="recibo-13-assinatura"><p>__________________________________________</p><p>{recibo.nome}</p><p>Identificação: __________________________________</p></div>{simulacao && <p className="recibo-13-aviso">MOCK — Documento fictício. Não comprova pagamento.</p>}</section>}
  </>;
}
