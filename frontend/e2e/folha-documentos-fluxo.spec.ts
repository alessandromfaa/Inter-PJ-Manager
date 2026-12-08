import { createHmac } from "node:crypto";
import { expect, test, type Browser } from "@playwright/test";

const usuarios: string[] = process.env.E2E_FOLHA_USERS ? JSON.parse(process.env.E2E_FOLHA_USERS) : [];
const origem = "http://127.0.0.1:18080";
const headers = { Origin: origem, "X-PJ-Request": "1" };

function codigo(uri: string, deslocamento: number) {
  const secret = new URL(uri).searchParams.get("secret");
  if (!secret) throw new Error("MFA sintético indisponível");
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  const bits = [...secret.replaceAll("=", "").toUpperCase()].map((c) => alphabet.indexOf(c).toString(2).padStart(5, "0")).join("");
  const key = Buffer.from(bits.match(/.{8}/g)?.map((byte) => parseInt(byte, 2)) ?? []);
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000) + deslocamento));
  const mac = createHmac("sha1", key).update(counter).digest();
  const offset = mac[mac.length - 1] & 15;
  return String((mac.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).padStart(6, "0");
}

async function entrar(browser: Browser, email: string) {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto("/");
  await page.getByLabel("E-mail").fill(email);
  await page.getByLabel("Senha").fill(process.env.E2E_PASSWORD!);
  await page.getByRole("button", { name: "Entrar", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Visão geral" })).toBeVisible();
  const inicio = await page.request.post("/api/mfa/iniciar", { headers, data: { senha: process.env.E2E_PASSWORD } });
  expect(inicio.status()).toBe(200);
  const { otpauth_uri: uri } = await inicio.json();
  const confirmacao = await page.request.post("/api/mfa/confirmar", { headers, data: { codigo: codigo(uri, -1) } });
  expect(confirmacao.status()).toBe(200);
  await page.getByRole("button", { name: "Folha MOCK" }).click();
  return { context, page, uri };
}

test("ajusta quinzena e corrige e finaliza recibo com MFA e administradores distintos", async ({ browser }) => {
  test.skip(usuarios.length !== 3, "Requer três administradores sintéticos E2E recém-provisionados");
  test.setTimeout(90_000);
  const [ajustador, autor, revisor] = await Promise.all(usuarios.map((email) => entrar(browser, email)));
  for (const pessoa of [ajustador, autor, revisor]) pessoa.page.setDefaultTimeout(10_000);
  const nome = `Funcionário teste ${crypto.randomUUID()}`;
  await ajustador.page.getByText("Cadastrar funcionário fictício", { exact: true }).first().click();
  await ajustador.page.getByLabel("Nome fictício").fill(nome);
  await ajustador.page.getByLabel("Salário mensal fictício").fill("3000,00");
  await ajustador.page.getByRole("button", { name: "Cadastrar funcionário fictício" }).click();
  await expect(ajustador.page.getByRole("combobox", { name: "Funcionário", exact: true })).not.toHaveValue("");
  await ajustador.page.getByLabel("Data do pagamento").fill("2099-12-05");
  await expect(ajustador.page.locator(".folha-total")).toContainText("R$ 1.500,00");
  await ajustador.page.getByText("Ajustar valor final fictício", { exact: true }).click();
  await ajustador.page.getByLabel("Valor final (R$)").fill("1550,00");
  await ajustador.page.getByLabel("Justificativa", { exact: true }).fill("Ajuste sintético");
  await ajustador.page.getByLabel("Código MFA para ajuste").fill(codigo(ajustador.uri, 0));
  await ajustador.page.getByRole("button", { name: "Salvar ajuste fictício" }).click();
  await expect(ajustador.page.locator(".folha-total")).toContainText("R$ 1.550,00");
  await ajustador.page.getByRole("button", { name: "Fechar quinzena fictícia" }).click();
  await expect(ajustador.page.getByText(/Quinzena fechada em MOCK/)).toBeVisible();
  for (const pessoa of [autor, revisor]) {
    await pessoa.page.reload();
    await pessoa.page.getByRole("button", { name: "Folha MOCK" }).click();
    await pessoa.page.getByRole("combobox", { name: "Funcionário", exact: true }).selectOption({ label: nome });
    await pessoa.page.getByLabel("Data do pagamento").fill("2099-12-05");
    await pessoa.page.getByText("Documentos anteriores e complementares", { exact: true }).click();
  }
  await autor.page.getByLabel("Ano de referência").fill("2099");
  await autor.page.getByLabel("Data do documento").fill("2099-12-05");
  await autor.page.getByLabel("Valor fictício (R$)").fill("500,00");
  await autor.page.getByLabel("Descrição ou justificativa").fill("Primeiro rascunho sintético");
  await autor.page.getByLabel("Código MFA do documento").fill(codigo(autor.uri, 0));
  await autor.page.getByRole("button", { name: "Criar rascunho fictício" }).click();
  await expect(autor.page.getByText("Primeiro rascunho sintético")).toBeVisible();
  await autor.page.getByLabel("Motivo do cancelamento").fill("Corrigir valor");
  await autor.page.getByLabel("Código MFA para cancelar").fill(codigo(autor.uri, 1));
  await autor.page.getByRole("button", { name: "Cancelar rascunho" }).click();
  await expect(autor.page.getByText("Motivo do cancelamento: Corrigir valor")).toBeVisible();
  await revisor.page.getByLabel("Ano de referência").fill("2099");
  await revisor.page.getByLabel("Data do documento").fill("2099-12-05");
  await revisor.page.getByLabel("Valor fictício (R$)").fill("550,00");
  await revisor.page.getByLabel("Descrição ou justificativa").fill("Recibo corrigido sintético");
  await revisor.page.getByLabel("Código MFA do documento").fill(codigo(revisor.uri, 0));
  await revisor.page.getByRole("button", { name: "Criar rascunho fictício" }).click();
  await expect(revisor.page.getByText("Recibo corrigido sintético")).toBeVisible();
  await ajustador.page.reload();
  await ajustador.page.getByRole("button", { name: "Folha MOCK" }).click();
  await ajustador.page.getByRole("combobox", { name: "Funcionário", exact: true }).selectOption({ label: nome });
  await ajustador.page.getByText("Documentos anteriores e complementares", { exact: true }).click();
  const item = ajustador.page.locator("li").filter({ hasText: "Recibo corrigido sintético" });
  await item.getByLabel("Código MFA para finalizar").fill(codigo(ajustador.uri, 1));
  await item.getByRole("button", { name: "Finalizar documento fictício" }).click();
  await expect(item).toContainText("Finalizado");
  await ajustador.page.evaluate(() => { window.print = () => {}; });
  await item.getByRole("button", { name: "Imprimir documento" }).click();
  await expect(ajustador.page.locator(".folha-document-print")).toContainText("R$ 550,00");
  const secao = revisor.page.locator(".folha-salary").filter({ has: revisor.page.getByRole("heading", { name: "Documentos fictícios" }) });
  await revisor.page.getByRole("combobox", { name: "Tipo", exact: true }).last().selectOption("COMPLEMENTAR");
  await secao.getByLabel("Data do documento").fill("2099-12-06");
  await secao.getByLabel("Valor fictício (R$)").fill("-50,00");
  await secao.getByLabel("Descrição ou justificativa").fill("Complemento sintético");
  await secao.getByLabel("Código MFA do documento").fill(codigo(revisor.uri, 1));
  await secao.getByRole("button", { name: "Criar rascunho fictício" }).click();
  await expect(secao.getByText("Complemento sintético")).toBeVisible();
  await expect(revisor.page.locator(".folha-total")).toContainText("R$ 1.550,00");
  await expect(revisor.page.getByRole("button", { name: "Preparar pagamento fictício" })).toBeVisible();
  await Promise.all([ajustador.context.close(), autor.context.close(), revisor.context.close()]);
});
