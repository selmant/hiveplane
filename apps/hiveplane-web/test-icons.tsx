import { createElement } from "react";
import { renderToString } from "react-dom/server";
import {
  IconOpenAI,
  IconAnthropic,
  IconGoogle,
  IconOllama,
  IconGenericProvider,
  IconEdit,
} from "./src/features/resources/icons";

try {
  console.log("IconOpenAI:", renderToString(createElement(IconOpenAI)));
  console.log("IconAnthropic:", renderToString(createElement(IconAnthropic)));
  console.log("IconGoogle:", renderToString(createElement(IconGoogle)));
  console.log("IconOllama:", renderToString(createElement(IconOllama)));
  console.log("IconGenericProvider:", renderToString(createElement(IconGenericProvider)));
  console.log("IconEdit:", renderToString(createElement(IconEdit)));
} catch (e) {
  console.error("Render failed with error:", e);
}
