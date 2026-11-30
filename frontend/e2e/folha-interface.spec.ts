import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test("folha oferece seleção rápida e mantém acessibilidade em desktop e celular", async ({ page }) => {
  await page.goto("/");
  await page.getByLabel("E-mail").fill(process.env.E2E_EMAIL!);
  await page.getByLabel("Senha").fill(process.env.E2E_PASSWORD!);
  await page.getByRole("button", { name: "Entrar", exact: true }).click();
  await page.getByRole("button", { name: "Folha MOCK" }).click();
  await page.getByLabel("Data do pagamento").fill("2026-12-05");
  await page.getByRole("button", { name: "Dia 20" }).click();
  await expect(page.getByLabel("Data do pagamento")).toHaveValue("2026-12-20");
  await page.getByText("Cadastrar funcionário fictício", { exact: true }).first().click();
  await expect(page.getByLabel("Nome fictício")).toBeVisible();
  const desktop = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"]).analyze();
  expect(desktop.violations.map(({ id, nodes }) => ({ id, elementos: nodes.map((node) => node.target) }))).toEqual([]);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.getByRole("button", { name: "Alternar tema" }).click();
  const mobile = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"]).analyze();
  expect(mobile.violations.map(({ id, nodes }) => ({ id, elementos: nodes.map((node) => node.target) }))).toEqual([]);
});
