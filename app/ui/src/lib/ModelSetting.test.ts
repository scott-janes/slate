import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { fakeBackend, defaultSettings } from "../test-fakes";
import ModelSetting from "./ModelSetting.svelte";

/** Renders the picker with the saved model and spies on its save and toast. */
function setup(model = "") {
  const onchange = vi.fn();
  const notice = vi.fn();
  render(ModelSetting, {
    label: "Embedding model",
    help: "Which model turns Pages into vectors for meaning search.",
    model,
    onchange,
    notice,
  });
  return { onchange, notice };
}

const picker = () => screen.getByRole("combobox", { name: "Embedding model" }) as HTMLSelectElement;
const options = () => Array.from(picker().options).map((o) => o.text);
const button = (name: string) => screen.getByRole("button", { name });

describe("Settings: Search's embedding model picker", () => {
  it("lists every model with its size, marking the downloaded and the active one", async () => {
    fakeBackend(
      {},
      {
        settings: {
          ...defaultSettings(),
          semantic: { enabled: false, model: "nomic-embed-text-v1.5" },
        },
        downloadedModels: ["all-MiniLM-L6-v2", "nomic-embed-text-v1.5"],
      },
    );
    setup("nomic-embed-text-v1.5");

    await waitFor(() => expect(options()).toHaveLength(6));
    expect(options()[0]).toContain("all-MiniLM-L6-v2 — the small fast default · 91 MB ✓");
    expect(options()[1]).toContain("nomic-embed-text-v1.5");
    expect(options()[1]).toContain("✓");
    expect(options()[1]).toContain("· active");
    expect(options()[3]).toContain("jina-embeddings-v2-base-code — tuned for code · 642 MB");
    expect(options()[3]).not.toContain("✓");
    expect(picker()).toHaveValue("nomic-embed-text-v1.5");
  });

  it("picking another model saves it with the other settings", async () => {
    fakeBackend({}, { downloadedModels: ["all-MiniLM-L6-v2"] });
    const { onchange } = setup("all-MiniLM-L6-v2");
    await waitFor(() => expect(options()).toHaveLength(6));

    await userEvent.selectOptions(picker(), "EmbeddingGemma-300M");

    expect(onchange).toHaveBeenCalledWith("EmbeddingGemma-300M");
  });

  it("a model that isn't downloaded offers Download, and downloading it turns it into Delete", async () => {
    const backend = fakeBackend({});
    setup("all-MiniLM-L6-v2");
    await waitFor(() => expect(options()).toHaveLength(6));
    expect(button("Download")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete" })).not.toBeInTheDocument();

    await userEvent.click(button("Download"));

    await waitFor(() => expect(backend.of("semantic_model_download")).toHaveLength(1));
    expect(backend.of("semantic_model_download")[0].args).toEqual({ id: "all-MiniLM-L6-v2" });
    await waitFor(() => expect(button("Delete")).toBeInTheDocument());
    expect(screen.queryByRole("button", { name: "Download" })).not.toBeInTheDocument();
  });

  it("the active model's Delete is disabled, with why", async () => {
    fakeBackend({}, { downloadedModels: ["all-MiniLM-L6-v2"] });
    setup("all-MiniLM-L6-v2");
    await waitFor(() => expect(options()).toHaveLength(6));

    expect(button("Delete")).toBeDisabled();
    expect(button("Delete")).toHaveAttribute("title", expect.stringContaining("pick another model"));
  });

  it("deleting asks first, then deletes the model", async () => {
    const backend = fakeBackend({}, { downloadedModels: ["nomic-embed-text-v1.5"] });
    setup("nomic-embed-text-v1.5");
    await waitFor(() => expect(options()).toHaveLength(6));

    await userEvent.click(button("Delete"));
    expect(backend.of("semantic_model_delete")).toHaveLength(0);
    expect(button("Delete?")).toBeEnabled();

    await userEvent.click(button("Delete?"));
    await waitFor(() => expect(backend.of("semantic_model_delete")).toHaveLength(1));
    expect(backend.of("semantic_model_delete")[0].args).toEqual({ id: "nomic-embed-text-v1.5" });
    await waitFor(() => expect(button("Download")).toBeInTheDocument());
  });

  it("a refused delete says why as a toast", async () => {
    const backend = fakeBackend({}, { downloadedModels: ["nomic-embed-text-v1.5"] });
    backend.fail(
      "semantic_model_delete",
      "`nomic-embed-text-v1.5` is the model semantic search uses: pick another model in Settings → Search first",
    );
    const { notice } = setup("nomic-embed-text-v1.5"); // selected, but not the active one
    await waitFor(() => expect(options()).toHaveLength(6));

    await userEvent.click(button("Delete"));
    await userEvent.click(button("Delete?"));

    await waitFor(() => expect(notice).toHaveBeenCalledTimes(1));
    expect(notice).toHaveBeenCalledWith(expect.stringContaining("pick another model"));
    expect(backend.of("semantic_model_delete")).toHaveLength(1);
  });
});
