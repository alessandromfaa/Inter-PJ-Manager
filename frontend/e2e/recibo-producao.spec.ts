import { expect, test } from "@playwright/test";

test("recibo de produção seleciona funcionário e imprime sem enviar dados", async ({ page }) => {
  const frontend = process.env.E2E_FRONTEND_ORIGIN ?? "http://127.0.0.1:18080";
  if (!["http://127.0.0.1:18080", "http://127.0.0.1:5173"].includes(frontend)) throw new Error("Origem de frontend de teste inválida.");
  await page.route("**/api/**", (route) => route.fulfill({ status: 404 }));
  await page.route("**/api/ambiente", (route) => route.fulfill({ json: "PRODUCTION" }));
  await page.route("**/api/session", (route) => route.fulfill({ json: { id: "usuario-sintetico", company_id: "empresa-sintetica", email: "teste@exemplo.invalid", company: "Empresa sintética", roles: ["ADMIN"] } }));
  await page.route("**/api/dashboard", (route) => route.fulfill({ json: { source: "MOCK", as_of: "2026-12-01", opening: 0, available: 0, incoming: 0, outgoing: 0, entries: [], summary: { settled_charge_cents: 0, pending_charge_cents: 0, scheduled_payment_cents: 0, unreconciled_count: 0 } } }));
  await page.route("**/api/recibos/funcionarios", (route) => route.fulfill({ json: [{ id: "sintetico", nome: "Pessoa sintética" }] }));
  await page.route("**/api/recibos/funcionarios/sugestoes", (route) => route.fulfill({ json: [{ funcionario_id: "sintetico", nome_atual: "Pessoa sintética", nome_sugerido: "Pessoa sintética completa" }] }));
  await page.goto(frontend);
  await page.getByRole("button", { name: "Recibo de 13º" }).click();
  await page.getByRole("combobox", { name: "Funcionário" }).selectOption("sintetico");
  await expect(page.getByRole("option", { name: "Pessoa sintética completa (nome do extrato; confira)" })).toHaveCount(1);
  await expect(page.getByText(/Nome encontrado no extrato/)).toBeVisible();
  await page.getByLabel("Valor do 13º (R$)").fill("550,00");
  let escritas = 0;
  page.on("request", (request) => { if (request.method() === "POST" && request.url().includes("/api/")) escritas++; });
  await page.evaluate(() => { window.print = () => {}; });
  await page.getByRole("button", { name: "Emitir documento", exact: true }).click();
  await page.emulateMedia({ media: "print" });
  const documento = page.locator(".recibo-13-simples");
  await expect(documento).toBeVisible();
  await expect(documento).toContainText("Pessoa sintética completa");
  await expect(documento).toContainText("R$ 550,00");
  await expect(documento).not.toContainText("MOCK");
  await expect(documento).not.toContainText("Documento para conferência. Não comprova pagamento.");
  expect(escritas).toBe(0);
  expect((await page.pdf({ format: "A4" })).byteLength).toBeGreaterThan(1000);
  await page.evaluate(() => window.dispatchEvent(new Event("afterprint")));
  await expect(documento).toHaveCount(0);
  await page.getByText("Cadastro e edição de funcionários").click();
  await expect(page.getByRole("button", { name: /Solicitar (cadastro|correção)/ })).toHaveCount(0);
});

test("cadastro solicita correção e apresenta aprovação independente", async ({ page }) => {
  const frontend = process.env.E2E_FRONTEND_ORIGIN ?? "http://127.0.0.1:18080";
  if (!["http://127.0.0.1:18080", "http://127.0.0.1:5173"].includes(frontend)) throw new Error("Origem de frontend de teste inválida.");
  let pendente = false;
  await page.route("**/api/**", (route) => route.fulfill({ status: 404 }));
  await page.route("**/api/ambiente", (route) => route.fulfill({ json: "PRODUCTION" }));
  await page.route("**/api/session", (route) => route.fulfill({ json: { id: "usuario-sintetico", company_id: "empresa-sintetica", email: "teste@exemplo.invalid", company: "Empresa sintética", roles: ["RECEIPT_EDITOR"] } }));
  await page.route("**/api/mfa", (route) => route.fulfill({ json: { habilitado: true } }));
  await page.route("**/api/recibos/funcionarios", (route) => route.fulfill({ json: [{ id: "sintetico", nome: "Pessoa" }] }));
  await page.route("**/api/recibos/funcionarios/sugestoes", (route) => route.fulfill({ json: [{ funcionario_id: "sintetico", nome_atual: "Pessoa", nome_sugerido: "Pessoa Completa" }] }));
  await page.route("**/api/recibos/funcionarios/solicitacoes", async (route) => {
    if (route.request().method() === "POST") {
      const body = route.request().postDataJSON();
      expect(body).toMatchObject({ funcionario_id: "sintetico", nome_anterior: "Pessoa", nome: "Pessoa Completa", codigo_mfa: "123456" });
      expect(body.idempotencia).toBeTruthy();
      pendente = true;
      return route.fulfill({ json: { id: "pedido", funcionario_id: "sintetico", nome_anterior: "Pessoa", nome: "Pessoa Completa", pode_aprovar: false } });
    }
    return route.fulfill({ json: pendente ? [{ id: "pedido", funcionario_id: "sintetico", nome_anterior: "Pessoa", nome: "Pessoa Completa", pode_aprovar: false }] : [] });
  });
  await page.goto(frontend);
  await page.getByRole("button", { name: "Recibo de 13º" }).click();
  await page.getByText("Cadastro e edição de funcionários").click();
  await page.getByRole("button", { name: "Usar sugestão" }).click();
  await expect(page.getByLabel("Nome completo")).toHaveValue("Pessoa Completa");
  await page.getByLabel("Código para solicitar").fill("123456");
  await page.getByRole("button", { name: "Solicitar correção" }).click();
  await expect(page.getByText("Aguardando aprovação de outro administrador.")).toBeVisible();
  await expect(page.getByText("Pessoa Completa", { exact: true })).toBeVisible();
});
