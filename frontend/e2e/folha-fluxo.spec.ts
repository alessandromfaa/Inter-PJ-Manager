import { createHmac } from "node:crypto";
import { expect, test, type Browser, type Page } from "@playwright/test";

const origem = "http://127.0.0.1:18080";
const cabecalhos = { Origin: origem, "X-PJ-Request": "1" };
const usuarios: string[] = process.env.E2E_FOLHA_USERS ? JSON.parse(process.env.E2E_FOLHA_USERS) : [];

function codigo(uri: string, deslocamento: number): string {
  const base32 = new URL(uri).searchParams.get("secret");
  if (!base32) throw new Error("Cadastro MFA sintético sem segredo");
  const alfabeto = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = "";
  for (const char of base32.replaceAll("=", "").toUpperCase()) {
    const value = alfabeto.indexOf(char);
    if (value < 0) throw new Error("Segredo MFA sintético inválido");
    bits += value.toString(2).padStart(5, "0");
  }
  const segredo = Buffer.from(bits.match(/.{8}/g)?.map((byte) => parseInt(byte, 2)) ?? []);
  const contador = Buffer.alloc(8);
  contador.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000) + deslocamento));
  const hmac = createHmac("sha1", segredo).update(contador).digest();
  const posicao = hmac[hmac.length - 1] & 15;
  return String((hmac.readUInt32BE(posicao) & 0x7fffffff) % 1_000_000).padStart(6, "0");
}

async function entrar(browser: Browser, email: string) {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto("/");
  await page.getByLabel("E-mail").fill(email);
  await page.getByLabel("Senha").fill(process.env.E2E_PASSWORD!);
  await page.getByRole("button", { name: "Entrar", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Visão geral" })).toBeVisible();
  return { context, page };
}

async function habilitarMfa(page: Page): Promise<string> {
  const iniciado = await page.request.post("/api/mfa/iniciar", { headers: cabecalhos, data: { senha: process.env.E2E_PASSWORD } });
  expect(iniciado.status()).toBe(200);
  const { otpauth_uri: uri } = await iniciado.json();
  const confirmado = await page.request.post("/api/mfa/confirmar", { headers: cabecalhos, data: { codigo: codigo(uri, -1) } });
  expect(confirmado.status()).toBe(200);
  return uri;
}

async function selecionar(page: Page, nome: string) {
  await page.getByRole("button", { name: "Folha MOCK" }).click();
  await page.getByRole("combobox", { name: "Funcionário", exact: true }).selectOption({ label: nome });
  await page.getByLabel("Data do pagamento").fill("2026-12-05");
}

test("fecha, aprova, agenda e simula liquidação com usuários e MFA separados", async ({ browser }) => {
  test.skip(usuarios.length !== 3, "Requer três administradores sintéticos E2E recém-provisionados");
  const autor = await entrar(browser, process.env.E2E_EMAIL!);
  await autor.page.getByRole("button", { name: "Folha MOCK" }).click();
  const nome = `Folha fluxo ${Date.now()}`;
  await autor.page.getByText("Cadastrar funcionário fictício", { exact: true }).first().click();
  await autor.page.getByLabel("Nome fictício").fill(nome);
  await autor.page.getByLabel("Salário mensal fictício (R$)").fill("3000,00");
  await autor.page.getByRole("button", { name: "Cadastrar funcionário fictício" }).click();
  await expect(autor.page.getByRole("combobox", { name: "Funcionário", exact: true })).toHaveValue(/.+/);
  await autor.page.getByLabel("Data do pagamento").fill("2026-12-05");
  await autor.page.getByLabel("Data", { exact: true }).fill("2026-12-05");
  await autor.page.getByRole("button", { name: "Salvar lançamento fictício" }).click();
  await expect(autor.page.locator(".folha-total").getByText("R$ 1.400,00")).toBeVisible();
  await autor.page.getByRole("button", { name: "Fechar quinzena fictícia" }).click();
  await expect(autor.page.getByText(/Quinzena fechada em MOCK/)).toBeVisible();
  await autor.page.getByRole("button", { name: "Preparar pagamento fictício" }).click();
  await expect(autor.page.locator(".folha-payment-status")).toHaveText("Aguardando aprovação");
  await expect(autor.page.getByRole("button", { name: "Aprovar pagamento fictício" })).toHaveCount(0);

  const aprovador = await entrar(browser, usuarios[0]);
  const uriA = await habilitarMfa(aprovador.page);
  await selecionar(aprovador.page, nome);
  await aprovador.page.getByLabel("Código MFA", { exact: true }).fill(codigo(uriA, 0));
  await aprovador.page.getByRole("button", { name: "Aprovar pagamento fictício" }).click();
  await expect(aprovador.page.locator(".folha-payment-status")).toHaveText("Aprovado em MOCK");

  const agendador = await entrar(browser, usuarios[1]);
  const uriB = await habilitarMfa(agendador.page);
  await selecionar(agendador.page, nome);
  await agendador.page.getByLabel("Código MFA para agendamento").fill(codigo(uriB, 0));
  await agendador.page.getByRole("button", { name: "Agendar ficticiamente" }).click();
  await expect(agendador.page.locator(".folha-payment-status")).toHaveText("Agendado em MOCK");

  const simulador = await entrar(browser, usuarios[2]);
  const uriC = await habilitarMfa(simulador.page);
  await selecionar(simulador.page, nome);
  await simulador.page.getByLabel("Código MFA para simulação").fill(codigo(uriC, 0));
  await simulador.page.getByRole("button", { name: "Simular liquidação" }).click();
  await expect(simulador.page.locator(".folha-payment-status")).toHaveText("Liquidação simulada");
  await expect(simulador.page.locator(".folha-flow-note")).toContainText("não representa crédito bancário");
  await Promise.all([autor.context.close(), aprovador.context.close(), agendador.context.close(), simulador.context.close()]);
});
