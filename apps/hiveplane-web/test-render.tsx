import { createElement } from "react";
import { renderToString } from "react-dom/server";
import { LlmCatalogPage } from "./src/features/llm/LlmCatalogPage";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";

const queryClient = new QueryClient();

try {
  const html = renderToString(
    createElement(
      QueryClientProvider,
      { client: queryClient },
      createElement(LlmCatalogPage, { companyId: "test" })
    )
  );
  console.log("Render successful, HTML length:", html.length);
} catch (e) {
  console.error("Render failed with error:", e);
}
