// Run asks for a plan's project and repo first: a run on a plan with no
// project, or a project with no repo in `_config.md`, never starts in the
// Space's folder. The picker is clickable and keyed; its answer is written
// by slate-core (`set_run_project`, faked at `invoke`), then the run goes on.
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App.svelte";
import type { RunPlace } from "./lib/api";
import { fakeBackend } from "./test-fakes";

vi.mock("mermaid", () => ({
  default: { render: async () => ({ svg: "<svg></svg>" }) },
}));

const PLAN = "plans/csv/plan.md";
const pages = (): Record<string, string> => ({
  [PLAN]: "---\ntype: plan\nstate: grilled\nsize: small\n---\n# CSV import\n",
});

const noProject: RunPlace = {
  cwd: null,
  project: null,
  need: "project",
  projects: [
    { name: "budget", repo: "~/git/budget", here: false, found: true },
    { name: "slate", repo: null, here: false, found: false },
  ],
};

const runButtonOf = (title: string) =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-card]"))
    .find((c) => c.querySelector("[data-card-title]")?.textContent?.trim() === title)
    ?.parentElement?.querySelector<HTMLButtonElement>("[data-testid=card-run]") ?? null;

async function runFromBoard(runPlace: RunPlace) {
  const backend = fakeBackend(pages(), { mode: "plan", runPlace });
  render(App);
  await waitFor(() => expect(runButtonOf("CSV import")).toBeTruthy());
  await userEvent.click(runButtonOf("CSV import")!);
  const dialog = await screen.findByRole("dialog", { name: "Project and repo" });
  return { backend, dialog };
}

describe("Run's project and repo picker", () => {
  it("Browse… beside the repo field picks the folder in Finder", async () => {
    const backend = fakeBackend(pages(), { mode: "plan", runPlace: noProject, picked: "/Users/me/git/slate" });
    render(App);
    await waitFor(() => expect(runButtonOf("CSV import")).toBeTruthy());
    await userEvent.click(runButtonOf("CSV import")!);
    const dialog = await screen.findByRole("dialog", { name: "Project and repo" });
    await userEvent.click(within(dialog).getByRole("option", { name: /slate/ }));
    await userEvent.click(within(dialog).getByRole("button", { name: "Browse…" }));

    await waitFor(() => expect(within(dialog).getByLabelText("Repo folder")).toHaveValue("/Users/me/git/slate"));
    expect(backend.of("pick_folder")[0].args).toEqual({ title: "Choose the repo for slate" });
  });

  it("asks first, and a project that has a repo runs straight away", async () => {
    const { backend, dialog } = await runFromBoard(noProject);
    expect(within(dialog).getByRole("heading")).toHaveTextContent("Which project?");
    expect(backend.of("agent_run")).toEqual([]);

    await userEvent.click(within(dialog).getByRole("option", { name: /budget/ }));

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("set_run_project")[0].args).toMatchObject({ space: "notes", path: PLAN, project: "budget", repo: null });
    expect(screen.queryByRole("dialog", { name: "Project and repo" })).toBeNull();
  });

  it("is keyed: a new project's name, ctrl-n, then its repo and enter", async () => {
    const { backend } = await runFromBoard(noProject);

    await userEvent.keyboard("csv-tools");
    await userEvent.keyboard("{Control>}n{/Control}");
    const repo = await screen.findByRole("textbox", { name: "Repo folder" });
    expect(repo).toHaveFocus();
    await userEvent.keyboard("~/git/csv-tools{Enter}");

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("set_run_project")[0].args).toMatchObject({ project: "csv-tools", repo: "~/git/csv-tools" });
  });

  it("moves with ctrl-j and asks for the repo of a project that has none", async () => {
    const { backend } = await runFromBoard(noProject);

    await userEvent.keyboard("{Control>}j{/Control}{Enter}");
    expect(await screen.findByRole("heading", { name: "slate's repo" })).toBeTruthy();
    // esc goes back to the projects; nothing written, nothing run.
    await userEvent.keyboard("{Escape}");
    expect(await screen.findByRole("heading", { name: "Which project?" })).toBeTruthy();
    expect(backend.of("set_run_project")).toEqual([]);
  });

  it("a project with no repo opens on the repo, and Save and run is a button", async () => {
    const { backend, dialog } = await runFromBoard({ cwd: null, project: "slate", need: "repo", projects: [{ name: "slate", repo: null, here: false, found: false }] });

    await userEvent.type(within(dialog).getByRole("textbox", { name: "Repo folder" }), "~/git/slate");
    await userEvent.click(within(dialog).getByRole("button", { name: /Save and run/ }));

    await waitFor(() => expect(backend.of("agent_run")).toHaveLength(1));
    expect(backend.of("set_run_project")[0].args).toMatchObject({ project: "slate", repo: "~/git/slate" });
  });

  it("cancel runs nothing; a refused repo says why and runs nothing", async () => {
    const { backend, dialog } = await runFromBoard(noProject);
    await userEvent.click(within(dialog).getByRole("button", { name: /Cancel/ }));
    expect(screen.queryByRole("dialog", { name: "Project and repo" })).toBeNull();

    backend.fail("set_run_project", "`~/notes` is in the Space's folder: an agent runs in the project's repo, never the Space's folder");
    await userEvent.click(runButtonOf("CSV import")!);
    await userEvent.click(await screen.findByRole("option", { name: /slate/ }));
    await userEvent.type(screen.getByRole("textbox", { name: "Repo folder" }), "~/notes{Enter}");

    expect(await screen.findByRole("alert")).toHaveTextContent("never the Space's folder");
    expect(backend.of("agent_run")).toEqual([]);
  });

  it("its key hints don't repeat the buttons' keys, and wrap rather than clip Choose", async () => {
    const { dialog } = await runFromBoard(noProject);

    const hints = within(dialog).getByLabelText("Keys");
    expect(hints).toHaveClass("min-w-0", "flex-wrap");
    expect(Array.from(hints.querySelectorAll("kbd")).map((k) => k.textContent)).toEqual(["<c-j>/<c-k>"]);
    expect(within(dialog).getByRole("button", { name: /^Choose/ })).toHaveClass("shrink-0");
  });

  it("writes its keys as the hints do: <c-n>, <esc>, <cr>", async () => {
    const { dialog } = await runFromBoard(noProject);

    expect(within(dialog).getByRole("option", { name: /New project/ })).toHaveTextContent("<c-n>");
    expect(within(dialog).getByRole("button", { name: /^Cancel/ })).toHaveTextContent("Cancel <esc>");
    expect(within(dialog).getByRole("button", { name: /^Choose/ })).toHaveTextContent("Choose <cr>");
  });
});
