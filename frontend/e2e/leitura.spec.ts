import { expect, test } from "@playwright/test";
test("leitura em homologação com respostas locais", async ({ page }) => {
  let synced = false;
  await page.route("**/api/**", async (route) => {
    const path = new URL(route.request().url()).pathname;
    const reply = (json: unknown) => route.fulfill({ json });
    if (path === "/api/ambiente") return reply("SANDBOX");
    if (path === "/api/session")
      return reply({
        email: "admin@local.test",
        roles: ["ADMIN"],
        company: "Empresa de ensaio",
      });
    if (path === "/api/sincronizar") {
      expect(route.request().method()).toBe("POST");
      synced = true;
      return route.fulfill({ status: 204 });
    }
    if (path === "/api/dashboard")
      return reply({
        source: "SANDBOX",
        certificate_expires_at: "2030-01-01T00:00:00Z",
        last_error: null,
        reading: synced
          ? {
              balance: {
                available: "12025",
                blocked_admin: null,
                blocked_court: null,
                blocked_check: null,
                credit_limit: null,
                reference_date: null,
              },
              synchronized_at: "2026-11-23T00:00:00Z",
              imported_from: "2026-11-01",
              imported_until: "2026-11-23",
            }
          : null,
      });
    if (path === "/api/extrato")
      return reply({
        entries: [{ transaction_id: "tarifa-1", date: "2026-11-23", included_on: null, cents: "-532", kind: "TARIFA", operation: "D", title: null, description: null, document_number: null }],
        has_more: false,
        summary: { total_entries: 1, incoming_cents: "0", outgoing_cents: "532", net_cents: "-532" },
      });
    return route.abort();
  });
  await page.goto(process.env.E2E_FRONTEND_ORIGIN ?? "/");
  await expect(page.getByText("SANDBOX · Homologação")).toBeVisible();
  await expect(
    page.getByText("Aguardando a primeira sincronização."),
  ).toBeVisible();
  await page.getByRole("button", { name: "Sincronizar leitura" }).click();
  await expect(page.getByText(/120,25/)).toBeVisible();
  await page.getByRole("button", { name: "Extrato", exact: true }).click();
  await expect(page.getByRole("cell", { name: /TARIFA/ })).toBeVisible();
});

test("sincronização atualiza o extrato aberto com a resposta mais recente", async ({ page }) => {
  let synced = false;
  await page.route("**/api/**", (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path === "/api/ambiente") return route.fulfill({ json: "PRODUCTION" });
    if (path === "/api/session") return route.fulfill({ json: { id: "sintetico", company_id: "empresa-sintetica", email: "admin@local.test", company: "Empresa de ensaio", roles: ["ADMIN"] } });
    if (path === "/api/sincronizar") { synced = true; return route.fulfill({ status: 204 }); }
    if (path === "/api/dashboard") return route.fulfill({ json: { source: "PRODUCTION", certificate_expires_at: "2030-01-01T00:00:00Z", last_error: null, reading: { balance: { available: "12025", blocked_admin: null, blocked_court: null, blocked_check: null, credit_limit: null, reference_date: null }, synchronized_at: synced ? "2026-12-07T12:01:00Z" : "2026-12-07T12:00:00Z", imported_from: "2026-11-01", imported_until: "2026-12-07" } } });
    if (path === "/api/extrato") return route.fulfill({ json: { entries: synced ? [{ transaction_id: "pix-sintetico", date: "2026-12-07", included_on: null, cents: "-100", kind: "PIX", operation: "D", title: "Pix enviado", description: "Pessoa sintética", document_number: null }] : [], has_more: false, summary: { total_entries: synced ? 1 : 0, incoming_cents: "0", outgoing_cents: synced ? "-100" : "0", net_cents: synced ? "-100" : "0" } } });
    return route.abort();
  });
  await page.goto(process.env.E2E_FRONTEND_ORIGIN ?? "/");
  await page.getByRole("button", { name: "Extrato", exact: true }).click();
  await expect(page.getByText("Nenhuma movimentação nesse período.")).toBeVisible();
  await page.getByRole("button", { name: "Sincronizar leitura" }).click();
  await expect(page.getByText("Pessoa sintética")).toBeVisible();
});
